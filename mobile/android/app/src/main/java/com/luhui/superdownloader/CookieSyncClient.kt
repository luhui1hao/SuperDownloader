package com.luhui.superdownloader

import android.net.Uri
import android.util.Base64
import android.webkit.CookieManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.Proxy
import java.net.URL
import java.net.URLEncoder
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

data class CookieSyncParams(
    val host: String,
    val port: Int,
    val token: String,
    val keyBytes: ByteArray,
)

data class CookieSyncResult(
    val platforms: List<String>,
    val displayNames: List<String>,
    val cookieCount: Int,
)

/**
 * Fetches an AES-256-GCM encrypted cookie bundle from the desktop SuperDownloader app over LAN
 * and imports all session cookies directly into Android's WebView [CookieManager].
 */
object CookieSyncClient {
    fun isCookieSyncUri(raw: String?): Boolean {
        val trimmed = raw?.trim().orEmpty()
        return trimmed.startsWith("superdownloader://cookie-sync", ignoreCase = true)
    }

    fun parseSyncUri(raw: String): CookieSyncParams {
        val trimmed = raw.trim()
        val uri = runCatching { Uri.parse(trimmed) }.getOrNull()
            ?: throw IllegalArgumentException("无法识别的同步二维码内容")

        if (!uri.scheme.equals("superdownloader", ignoreCase = true) ||
            !uri.host.equals("cookie-sync", ignoreCase = true)
        ) {
            throw IllegalArgumentException("不是有效的 SuperDownloader 登录同步二维码")
        }

        val version = uri.getQueryParameter("v")?.toIntOrNull() ?: 1
        if (version != 1) {
            throw IllegalArgumentException("不支持的同步协议版本 (v=$version)，请更新应用")
        }

        val host = uri.getQueryParameter("h")?.trim().orEmpty()
        val port = uri.getQueryParameter("p")?.toIntOrNull() ?: -1
        val token = uri.getQueryParameter("t")?.trim().orEmpty()
        val keyB64 = uri.getQueryParameter("k")?.trim().orEmpty()

        if (host.isEmpty() || port !in 1..65535 || token.isEmpty() || keyB64.isEmpty()) {
            throw IllegalArgumentException("同步二维码参数不完整，请在桌面端重新生成")
        }

        val keyBytes = runCatching { decodeBase64Url(keyB64) }.getOrNull()
            ?.takeIf { it.size == 32 }
            ?: throw IllegalArgumentException("同步密钥格式无效")

        return CookieSyncParams(
            host = host,
            port = port,
            token = token,
            keyBytes = keyBytes,
        )
    }

    suspend fun syncFromDesktop(rawUri: String): CookieSyncResult {
        val params = parseSyncUri(rawUri)
        val bundleJson = withContext(Dispatchers.IO) {
            fetchAndDecryptBundle(params)
        }
        return importBundleToCookieManager(bundleJson)
    }

    private fun fetchAndDecryptBundle(params: CookieSyncParams): JSONObject {
        val encodedToken = URLEncoder.encode(params.token, "UTF-8")
        val endpoint = URL("http://${params.host}:${params.port}/cookie-sync?t=$encodedToken")
        // Explicitly bypass any configured proxy so local LAN sync works even with a proxy enabled.
        val conn = (endpoint.openConnection(Proxy.NO_PROXY) as HttpURLConnection).apply {
            requestMethod = "GET"
            connectTimeout = 8_000
            readTimeout = 8_000
            useCaches = false
        }

        val statusCode: Int
        val bodyText: String
        try {
            statusCode = conn.responseCode
            val stream = if (statusCode in 200..299) conn.inputStream else conn.errorStream
            bodyText = stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }.orEmpty()
        } catch (e: IOException) {
            throw IOException(
                "无法连接桌面端 (${params.host}:${params.port})，请确认手机与电脑在同一 Wi-Fi 局域网且桌面端二维码仍开启",
                e,
            )
        } finally {
            conn.disconnect()
        }

        if (statusCode !in 200..299) {
            val serverMsg = runCatching {
                JSONObject(bodyText).optString("error").takeIf { it.isNotBlank() }
            }.getOrNull()
            throw IOException(serverMsg ?: "桌面端拒绝同步 (HTTP $statusCode)，请重新生成二维码")
        }

        val envelope = JSONObject(bodyText)
        val nonce = decodeBase64Url(envelope.getString("nonce"))
        val ciphertext = decodeBase64Url(envelope.getString("ciphertext"))
        if (nonce.size != 12 || ciphertext.size < 16) {
            throw IOException("同步密文格式无效")
        }

        val plaintext = try {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            val keySpec = SecretKeySpec(params.keyBytes, "AES")
            cipher.init(Cipher.DECRYPT_MODE, keySpec, GCMParameterSpec(128, nonce))
            cipher.doFinal(ciphertext)
        } catch (e: Exception) {
            throw IOException("解密同步数据失败，请重新扫码", e)
        }

        return JSONObject(String(plaintext, Charsets.UTF_8))
    }

    private suspend fun importBundleToCookieManager(bundle: JSONObject): CookieSyncResult =
        withContext(Dispatchers.Main) {
            val cookieManager = CookieManager.getInstance()
            cookieManager.setAcceptCookie(true)

            val rfc1123 = SimpleDateFormat("EEE, dd MMM yyyy HH:mm:ss 'GMT'", Locale.US).apply {
                timeZone = TimeZone.getTimeZone("GMT")
            }

            val sitesArray = bundle.optJSONArray("sites")
                ?: throw IOException("同步数据中缺少站点信息")

            val syncedPlatforms = mutableListOf<String>()
            val syncedDisplayNames = mutableListOf<String>()
            var importedCount = 0

            for (i in 0 until sitesArray.length()) {
                val siteObj = sitesArray.optJSONObject(i) ?: continue
                val platform = siteObj.optString("platform").trim()
                val displayName = siteObj.optString("displayName").trim().ifEmpty { platform }
                val cookiesArray = siteObj.optJSONArray("cookies") ?: continue
                var siteImported = 0

                for (j in 0 until cookiesArray.length()) {
                    val c = cookiesArray.optJSONObject(j) ?: continue
                    val rawDomain = c.optString("domain").trim().lowercase()
                    val name = c.optString("name").trim()
                    val value = c.optString("value").trim()
                    if (rawDomain.isEmpty() || name.isEmpty() || value.isEmpty()) continue

                    val path = c.optString("path", "/").trim().ifEmpty { "/" }
                    val secure = c.optBoolean("secure", true)
                    val httpOnly = c.optBoolean("httpOnly", false)
                    val expiresSec = c.optLong("expires", 0L)

                    val isDomainCookie = rawDomain.startsWith(".")
                    val cleanHost = rawDomain.trimStart('.')
                    val targetOrigin = if (isDomainCookie) {
                        "https://www.$cleanHost/"
                    } else {
                        "https://$cleanHost/"
                    }

                    val header = buildString {
                        append(name)
                        append('=')
                        append(value)
                        append("; Path=")
                        append(path)
                        if (isDomainCookie) {
                            append("; Domain=")
                            append(rawDomain)
                        }
                        if (expiresSec > 0L) {
                            append("; Expires=")
                            append(rfc1123.format(Date(expiresSec * 1000L)))
                        }
                        if (secure) {
                            append("; Secure")
                        }
                        if (httpOnly) {
                            append("; HttpOnly")
                        }
                    }

                    cookieManager.setCookie(targetOrigin, header)
                    siteImported += 1
                    importedCount += 1
                }

                if (siteImported > 0) {
                    syncedPlatforms += platform
                    syncedDisplayNames += displayName
                }
            }

            cookieManager.flush()
            if (importedCount == 0) {
                throw IOException("桌面端未包含可导入的有效 Cookie")
            }

            CookieSyncResult(
                platforms = syncedPlatforms,
                displayNames = syncedDisplayNames,
                cookieCount = importedCount,
            )
        }

    private fun decodeBase64Url(encoded: String): ByteArray =
        Base64.decode(encoded, Base64.URL_SAFE or Base64.NO_WRAP or Base64.NO_PADDING)
}
