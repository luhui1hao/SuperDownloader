package com.luhui.superdownloader

import android.content.ContentValues
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException

/**
 * Saves downloaded photos and videos into Android's system Gallery via Scoped Storage `MediaStore`.
 */
object MediaStoreSaver {
    private const val ALBUM_FOLDER = "SuperDownloader"

    suspend fun saveToGallery(
        context: Context,
        sourceFile: File,
        displayName: String,
        ext: String,
        isVideo: Boolean,
    ) = withContext(Dispatchers.IO) {
        val normalizedExt = ext.trim().trimStart('.').lowercase()
            .ifBlank { if (isVideo) "mp4" else "jpg" }

        if (isVideo) {
            writeToMediaStore(
                context = context,
                sourceFile = sourceFile,
                displayName = displayName,
                ext = normalizedExt,
                mimeType = resolveVideoMimeType(normalizedExt),
                isVideo = true,
            )
            return@withContext
        }

        // Inspect actual image magic bytes so mismatched extensions (e.g. XHS/Douyin WebP/AVIF
        // served on `.jpg` URLs) are saved with an accurate MIME/extension or transcoded to JPEG.
        val detectedExt = detectImageFormat(sourceFile) ?: normalizedExt
        val needsJpegTranscode = (detectedExt == "avif" || detectedExt == "heic") &&
            Build.VERSION.SDK_INT < Build.VERSION_CODES.S

        if (!needsJpegTranscode) {
            val savedDirectly = runCatching {
                writeToMediaStore(
                    context = context,
                    sourceFile = sourceFile,
                    displayName = displayName,
                    ext = detectedExt,
                    mimeType = resolveImageMimeType(detectedExt),
                    isVideo = false,
                )
            }
            if (savedDirectly.isSuccess) return@withContext
        }

        // Fallback: decode WebP/AVIF/HEIC or mismatched image bytes into a universal high-quality JPEG.
        val transcoded = File.createTempFile("sd_img_", ".jpg", context.cacheDir)
        try {
            val bitmap = decodeBitmap(sourceFile)
                ?: throw IOException("Unsupported image format ($detectedExt)")
            try {
                transcoded.outputStream().use { out ->
                    if (!bitmap.compress(Bitmap.CompressFormat.JPEG, 96, out)) {
                        throw IOException("Failed to encode fallback JPEG")
                    }
                }
            } finally {
                bitmap.recycle()
            }
            writeToMediaStore(
                context = context,
                sourceFile = transcoded,
                displayName = displayName,
                ext = "jpg",
                mimeType = "image/jpeg",
                isVideo = false,
            )
        } finally {
            transcoded.delete()
        }
    }

    suspend fun saveAudioToMusic(
        context: Context,
        sourceFile: File,
        displayName: String,
        ext: String,
    ) = withContext(Dispatchers.IO) {
        val normalizedExt = ext.trim().trimStart('.').lowercase().ifBlank { "m4a" }
        val mimeType = when (normalizedExt) {
            "mp3" -> "audio/mpeg"
            "flac" -> "audio/flac"
            "wav" -> "audio/wav"
            "ogg", "opus" -> "audio/ogg"
            else -> "audio/mp4"
        }
        val resolver = context.contentResolver
        val collection = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        } else {
            MediaStore.Audio.Media.EXTERNAL_CONTENT_URI
        }
        val values = ContentValues().apply {
            put(MediaStore.Audio.Media.DISPLAY_NAME, "$displayName.$normalizedExt")
            put(MediaStore.Audio.Media.MIME_TYPE, mimeType)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                put(MediaStore.Audio.Media.RELATIVE_PATH, "${Environment.DIRECTORY_MUSIC}/$ALBUM_FOLDER")
                put(MediaStore.Audio.Media.IS_PENDING, 1)
            }
        }
        val uri = resolver.insert(collection, values)
            ?: throw IOException("Failed to create MediaStore audio entry")
        try {
            resolver.openOutputStream(uri)?.use { out ->
                sourceFile.inputStream().use { input -> input.copyTo(out) }
            } ?: throw IOException("Failed to open MediaStore audio output stream")
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val done = ContentValues().apply { put(MediaStore.Audio.Media.IS_PENDING, 0) }
                resolver.update(uri, done, null, null)
            }
        } catch (err: Throwable) {
            resolver.delete(uri, null, null)
            throw err
        }
    }

    private fun writeToMediaStore(
        context: Context,
        sourceFile: File,
        displayName: String,
        ext: String,
        mimeType: String,
        isVideo: Boolean,
    ) {
        val resolver = context.contentResolver
        val collection = if (isVideo) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
            } else {
                MediaStore.Video.Media.EXTERNAL_CONTENT_URI
            }
        } else {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
            } else {
                MediaStore.Images.Media.EXTERNAL_CONTENT_URI
            }
        }

        val relativeDir = if (isVideo) {
            "${Environment.DIRECTORY_MOVIES}/$ALBUM_FOLDER"
        } else {
            "${Environment.DIRECTORY_PICTURES}/$ALBUM_FOLDER"
        }

        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, "$displayName.$ext")
            put(MediaStore.MediaColumns.MIME_TYPE, mimeType)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                put(MediaStore.MediaColumns.RELATIVE_PATH, relativeDir)
                put(MediaStore.MediaColumns.IS_PENDING, 1)
            }
        }

        val uri = resolver.insert(collection, values)
            ?: throw IOException("Failed to create MediaStore entry")

        try {
            resolver.openOutputStream(uri)?.use { out ->
                sourceFile.inputStream().use { input ->
                    input.copyTo(out)
                }
            } ?: throw IOException("Failed to open MediaStore output stream")

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                values.clear()
                values.put(MediaStore.MediaColumns.IS_PENDING, 0)
                resolver.update(uri, values, null, null)
            }
        } catch (error: Throwable) {
            resolver.delete(uri, null, null)
            throw error
        }
    }

    private fun decodeBitmap(file: File): Bitmap? {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            val decoded = runCatching {
                val source = ImageDecoder.createSource(file)
                ImageDecoder.decodeBitmap(source) { decoder, _, _ ->
                    decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                }
            }.getOrNull()
            if (decoded != null) return decoded
        }
        return BitmapFactory.decodeFile(file.absolutePath)
    }

    private fun detectImageFormat(file: File): String? {
        val header = ByteArray(16)
        val read = runCatching {
            file.inputStream().use { it.read(header) }
        }.getOrDefault(0)
        if (read < 4) return null

        // JPEG: FF D8 FF
        if (header[0] == 0xFF.toByte() && header[1] == 0xD8.toByte() && header[2] == 0xFF.toByte()) {
            return "jpg"
        }
        // PNG: 89 50 4E 47 0D 0A 1A 0A
        if (read >= 8 &&
            header[0] == 0x89.toByte() &&
            header[1] == 0x50.toByte() &&
            header[2] == 0x4E.toByte() &&
            header[3] == 0x47.toByte()
        ) {
            return "png"
        }
        // GIF: GIF87a / GIF89a
        if (header[0] == 'G'.code.toByte() &&
            header[1] == 'I'.code.toByte() &&
            header[2] == 'F'.code.toByte() &&
            header[3] == '8'.code.toByte()
        ) {
            return "gif"
        }
        // WebP: RIFF....WEBP
        if (read >= 12 &&
            header[0] == 'R'.code.toByte() &&
            header[1] == 'I'.code.toByte() &&
            header[2] == 'F'.code.toByte() &&
            header[3] == 'F'.code.toByte() &&
            header[8] == 'W'.code.toByte() &&
            header[9] == 'E'.code.toByte() &&
            header[10] == 'B'.code.toByte() &&
            header[11] == 'P'.code.toByte()
        ) {
            return "webp"
        }
        // ISO BMFF (AVIF / HEIC): ....ftypXXXX
        if (read >= 12 &&
            header[4] == 'f'.code.toByte() &&
            header[5] == 't'.code.toByte() &&
            header[6] == 'y'.code.toByte() &&
            header[7] == 'p'.code.toByte()
        ) {
            val brand = String(header, 8, 4, Charsets.US_ASCII).lowercase()
            return when (brand) {
                "avif", "avis" -> "avif"
                "heic", "heix", "hevc", "hevx", "mif1", "msf1" -> "heic"
                else -> null
            }
        }
        return null
    }

    private fun resolveVideoMimeType(lower: String): String = when (lower) {
        "mov" -> "video/quicktime"
        "webm" -> "video/webm"
        else -> "video/mp4"
    }

    private fun resolveImageMimeType(lower: String): String = when (lower) {
        "png" -> "image/png"
        "webp" -> "image/webp"
        "gif" -> "image/gif"
        "avif" -> "image/avif"
        "heic", "heif" -> "image/heic"
        else -> "image/jpeg"
    }
}
