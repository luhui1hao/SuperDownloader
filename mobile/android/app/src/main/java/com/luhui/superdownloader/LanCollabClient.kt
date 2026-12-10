package com.luhui.superdownloader

import android.content.Context
import android.net.Uri
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

data class RemoteDesktopEndpoint(
    val host: String,
    val port: Int,
    val token: String,
)

data class AppReleaseInfo(
    val tagName: String,
    val htmlUrl: String,
    val apkDownloadUrl: String?,
    val notes: String,
)

object LanCollabClient {
    fun parseRemotePushUri(rawUri: String): RemoteDesktopEndpoint? {
        val uri = runCatching { Uri.parse(rawUri.trim()) }.getOrNull() ?: return null
        if (uri.scheme != "superdownloader" || uri.host != "remote-push") return null
        val host = uri.getQueryParameter("host")?.trim().orEmpty()
        val port = uri.getQueryParameter("port")?.toIntOrNull() ?: return null
        val token = uri.getQueryParameter("token")?.trim().orEmpty()
        if (host.isEmpty() || token.isEmpty() || port !in 1..65535) return null
        return RemoteDesktopEndpoint(host, port, token)
    }

    suspend fun pushUrlToDesktop(
        endpoint: RemoteDesktopEndpoint,
        url: String,
        mode: String = "media",
    ): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            val conn = (URL("http://${endpoint.host}:${endpoint.port}/push").openConnection() as HttpURLConnection).apply {
                requestMethod = "POST"
                connectTimeout = 5000
                readTimeout = 8000
                doOutput = true
                setRequestProperty("Authorization", "Bearer ${endpoint.token}")
                setRequestProperty("Content-Type", "application/json")
            }
            val body = JSONObject()
                .put("url", url.trim())
                .put("mode", mode)
                .toString()
            conn.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
            val code = conn.responseCode
            conn.disconnect()
            if (code !in 200..299) {
                throw IllegalStateException("桌面端返回 HTTP $code")
            }
        }
    }

    suspend fun pullSharedFileToGallery(
        context: Context,
        rawUri: String,
    ): Result<String> = withContext(Dispatchers.IO) {
        runCatching {
            val uri = Uri.parse(rawUri.trim())
            val downloadUrl: String
            val filename: String
            if (uri.scheme == "superdownloader" && uri.host == "pull-file") {
                val host = uri.getQueryParameter("host") ?: error("缺少主机地址")
                val port = uri.getQueryParameter("port") ?: error("缺少端口")
                val token = uri.getQueryParameter("token") ?: error("缺少令牌")
                filename = uri.getQueryParameter("name")?.ifBlank { "desktop_share.mp4" } ?: "desktop_share.mp4"
                downloadUrl = "http://$host:$port/download/$token"
            } else if (uri.scheme == "http" || uri.scheme == "https") {
                downloadUrl = rawUri.trim()
                filename = uri.lastPathSegment?.ifBlank { "desktop_share.mp4" } ?: "desktop_share.mp4"
            } else {
                error("无效的局域网传文件二维码")
            }

            val ext = filename.substringAfterLast('.', "mp4").lowercase()
            val stem = filename.substringBeforeLast('.', filename).ifBlank { "desktop_share" }
            val tempFile = File.createTempFile("sd_lan_", ".$ext", context.cacheDir)
            try {
                val conn = (URL(downloadUrl).openConnection() as HttpURLConnection).apply {
                    connectTimeout = 8000
                    readTimeout = 60000
                }
                if (conn.responseCode !in 200..299) {
                    error("拉取文件失败：HTTP ${conn.responseCode}")
                }
                conn.inputStream.use { input ->
                    tempFile.outputStream().use { output -> input.copyTo(output) }
                }
                conn.disconnect()

                val isAudio = ext in setOf("mp3", "m4a", "flac", "wav", "ogg", "aac")
                val isVideo = ext in setOf("mp4", "mov", "mkv", "webm", "m4v", "ts")
                if (isAudio) {
                    MediaStoreSaver.saveAudioToMusic(context, tempFile, stem, ext)
                } else {
                    MediaStoreSaver.saveToGallery(context, tempFile, stem, ext, isVideo)
                }
                filename
            } finally {
                tempFile.delete()
            }
        }
    }

    suspend fun checkLatestGitHubRelease(
        repo: String = "luhui1hao/SuperDownloader",
    ): Result<AppReleaseInfo> = withContext(Dispatchers.IO) {
        runCatching {
            val conn = (URL("https://api.github.com/repos/$repo/releases/latest").openConnection() as HttpURLConnection).apply {
                connectTimeout = 8000
                readTimeout = 10000
                setRequestProperty("Accept", "application/vnd.github+json")
                setRequestProperty("User-Agent", "SuperDownloader-Android")
            }
            if (conn.responseCode !in 200..299) {
                error("检查更新失败：HTTP ${conn.responseCode}")
            }
            val text = conn.inputStream.bufferedReader().use { it.readText() }
            conn.disconnect()
            val json = JSONObject(text)
            val assets = json.optJSONArray("assets")
            var apkUrl: String? = null
            if (assets != null) {
                for (i in 0 until assets.length()) {
                    val asset = assets.optJSONObject(i) ?: continue
                    val name = asset.optString("name", "")
                    if (name.endsWith(".apk", ignoreCase = true)) {
                        apkUrl = asset.optString("browser_download_url", "").ifBlank { null }
                        break
                    }
                }
            }
            AppReleaseInfo(
                tagName = json.optString("tag_name", ""),
                htmlUrl = json.optString("html_url", "https://github.com/$repo/releases/latest"),
                apkDownloadUrl = apkUrl,
                notes = json.optString("body", ""),
            )
        }
    }
}
