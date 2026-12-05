package com.luhui.superdownloader

import android.content.ContentValues
import android.content.Context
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

        val mimeType = resolveMimeType(ext, isVideo)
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

    private fun resolveMimeType(ext: String, isVideo: Boolean): String {
        val lower = ext.lowercase()
        return if (isVideo) {
            when (lower) {
                "mov" -> "video/quicktime"
                "webm" -> "video/webm"
                else -> "video/mp4"
            }
        } else {
            when (lower) {
                "png" -> "image/png"
                "webp" -> "image/webp"
                "gif" -> "image/gif"
                "avif" -> "image/avif"
                else -> "image/jpeg"
            }
        }
    }
}
