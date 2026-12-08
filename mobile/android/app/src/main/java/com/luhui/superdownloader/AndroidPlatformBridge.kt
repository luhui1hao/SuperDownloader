package com.luhui.superdownloader

import android.annotation.SuppressLint
import android.content.Context
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.MediaMuxer
import android.os.Handler
import android.os.Looper
import android.webkit.CookieManager
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import org.json.JSONTokener
import uniffi.sd_ffi.FfiException
import uniffi.sd_ffi.FfiPlatformBridge
import java.io.File
import java.nio.ByteBuffer
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

/**
 * Native Android implementation of `sd-core`'s `PlatformBridge`.
 *
 * Provides:
 * 1. Live WebView cookies via `android.webkit.CookieManager`
 * 2. Offscreen WebView JS evaluation for anti-bot fallback
 * 3. Zero-FFmpeg lossless MP4+M4A muxing via Android's built-in `MediaExtractor` + `MediaMuxer`
 */
class AndroidPlatformBridge(private val appContext: Context) : FfiPlatformBridge {

    override suspend fun getCookies(url: String): String? = withContext(Dispatchers.Main) {
        runCatching {
            CookieManager.getInstance().getCookie(url)?.takeIf { it.isNotBlank() }
        }.getOrNull()
    }

    @SuppressLint("SetJavaScriptEnabled")
    override suspend fun fetchViaWebview(url: String, script: String): String =
        withContext(Dispatchers.Main) {
            suspendCancellableCoroutine { cont ->
                val webView = WebView(appContext)
                webView.settings.javaScriptEnabled = true
                webView.settings.domStorageEnabled = true
                webView.settings.mediaPlaybackRequiresUserGesture = false
                webView.settings.useWideViewPort = true
                webView.settings.loadWithOverviewMode = true
                // Use Desktop Chrome UA for desktop web player / SSR pages (Douyin & Xiaohongshu explore),
                // otherwise strip WebView markers so mobile sites treat it as normal Mobile Chrome.
                val isDesktopWeb = url.contains("www.douyin.com/video/") ||
                    url.contains("www.douyin.com/note/") ||
                    url.contains("xiaohongshu.com/explore/")
                if (isDesktopWeb) {
                    webView.settings.userAgentString = DESKTOP_CHROME_UA
                    webView.layout(0, 0, 1280, 720)
                } else {
                    webView.settings.userAgentString =
                        sanitizeMobileUserAgent(webView.settings.userAgentString)
                    webView.layout(0, 0, 390, 844)
                }
                val cookieManager = CookieManager.getInstance()
                cookieManager.setAcceptCookie(true)
                cookieManager.setAcceptThirdPartyCookies(webView, true)

                val mainHandler = Handler(Looper.getMainLooper())
                var settled = false
                var pollingStarted = false
                val capturedMediaUrl = java.util.concurrent.atomic.AtomicReference<String?>(null)

                val networkHookJs = """
                    (function(){
                      if (window.__SD_HOOKED__) return;
                      window.__SD_HOOKED__ = true;
                      const origOpen = XMLHttpRequest.prototype.open;
                      XMLHttpRequest.prototype.open = function(m, u) {
                        this.__sdUrl = String(u || '');
                        return origOpen.apply(this, arguments);
                      };
                      const origSend = XMLHttpRequest.prototype.send;
                      XMLHttpRequest.prototype.send = function() {
                        this.addEventListener('load', function() {
                          try {
                            if (this.__sdUrl && this.__sdUrl.includes('/aweme/v1/web/aweme/detail/') && this.responseText && this.responseText.includes('aweme_detail')) {
                              window.__SD_AWEME_JSON__ = this.responseText;
                            }
                          } catch (e) {}
                        });
                        return origSend.apply(this, arguments);
                      };
                      const origFetch = window.fetch;
                      if (origFetch) {
                        window.fetch = function(input) {
                          const u = typeof input === 'string' ? input : (input && input.url) || '';
                          return origFetch.apply(this, arguments).then(function(res) {
                            if (u.includes('/aweme/v1/web/aweme/detail/')) {
                              res.clone().text().then(function(t) {
                                if (t && t.includes('aweme_detail')) window.__SD_AWEME_JSON__ = t;
                              }).catch(function(){});
                            }
                            return res;
                          });
                        };
                      }
                    })();
                """.trimIndent()

                fun cleanup() {
                    mainHandler.removeCallbacksAndMessages(null)
                    webView.stopLoading()
                    webView.destroy()
                }

                fun cleanupAndFinish(result: String) {
                    if (settled) return
                    settled = true
                    cleanup()
                    if (cont.isActive) cont.resume(result)
                }

                fun cleanupAndFail(error: Throwable) {
                    if (settled) return
                    settled = true
                    cleanup()
                    if (cont.isActive) cont.resumeWithException(error)
                }

                fun pollScript(attempt: Int) {
                    if (settled) return
                    val js = if (script.isBlank()) "document.documentElement.outerHTML" else script
                    val mediaUrl = capturedMediaUrl.get()
                    val injected = buildString {
                        append(networkHookJs)
                        append('\n')
                        if (mediaUrl != null) {
                            append("window.__SD_CAPTURED_MEDIA__ = ${org.json.JSONObject.quote(mediaUrl)};\n")
                        }
                        append("($js)")
                    }
                    webView.evaluateJavascript(injected) { rawJsonString ->
                        if (settled) return@evaluateJavascript
                        val unescaped = if (rawJsonString == null || rawJsonString == "null") {
                            ""
                        } else {
                            runCatching {
                                JSONTokener(rawJsonString).nextValue()?.toString() ?: ""
                            }.getOrDefault(rawJsonString)
                        }

                        val isPending = unescaped.isBlank() || unescaped == "__SD_PENDING__"
                        if (!isPending) {
                            android.util.Log.i("SDWebView", "RESOLVED len=${unescaped.length} preview=${unescaped.take(180)}")
                            cleanupAndFinish(unescaped)
                        } else if (attempt >= 35) {
                            val fallback = capturedMediaUrl.get()?.let {
                                """{"fallbackVideo":${org.json.JSONObject.quote(it)},"title":""}"""
                            } ?: ""
                            cleanupAndFinish(fallback)
                        } else {
                            mainHandler.postDelayed({ pollScript(attempt + 1) }, 400L)
                        }
                    }
                }

                webView.webViewClient = object : WebViewClient() {
                    override fun shouldOverrideUrlLoading(
                        view: WebView?,
                        request: WebResourceRequest?,
                    ): Boolean {
                        val scheme = request?.url?.scheme?.lowercase() ?: return false
                        return scheme !in ALLOWED_WEB_SCHEMES
                    }

                    override fun onPageStarted(
                        view: WebView?,
                        pageUrl: String?,
                        favicon: android.graphics.Bitmap?,
                    ) {
                        super.onPageStarted(view, pageUrl, favicon)
                        view?.evaluateJavascript(networkHookJs, null)
                    }

                    override fun onPageCommitVisible(view: WebView?, pageUrl: String?) {
                        super.onPageCommitVisible(view, pageUrl)
                        view?.evaluateJavascript(networkHookJs, null)
                    }

                    override fun onReceivedError(
                        view: WebView?,
                        request: WebResourceRequest?,
                        error: WebResourceError?,
                    ) {
                        super.onReceivedError(view, request, error)
                        if (request?.isForMainFrame == true && error != null) {
                            val code = error.errorCode
                            if (code == ERROR_HOST_LOOKUP ||
                                code == ERROR_CONNECT ||
                                code == ERROR_TIMEOUT ||
                                code == ERROR_PROXY_AUTHENTICATION
                            ) {
                                cleanupAndFail(
                                    FfiException.Network(
                                        error.description?.toString()?.takeIf { it.isNotBlank() }
                                            ?: "WebView network error ($code)"
                                    )
                                )
                            }
                        }
                    }

                    override fun shouldInterceptRequest(
                        view: WebView?,
                        request: WebResourceRequest?,
                    ): android.webkit.WebResourceResponse? {
                        val reqUrl = request?.url?.toString()
                        if (reqUrl != null) {
                            val lower = reqUrl.lowercase()
                            if (lower.contains("/aweme/v1/web/aweme/detail/")) {
                                mainHandler.post {
                                    if (!settled) webView.evaluateJavascript(networkHookJs, null)
                                }
                            }
                            if (capturedMediaUrl.get() == null &&
                                !lower.contains("douyinstatic.com") &&
                                !lower.contains("uuu_265") &&
                                (lower.contains("douyinvod.com") ||
                                    lower.contains("douyincdn.com") ||
                                    lower.contains("mime_type=video_mp4") ||
                                    lower.contains("/aweme/v1/play") ||
                                    lower.contains("/video/tos/") ||
                                    (lower.contains("xhscdn.com") && lower.contains(".mp4")) ||
                                    lower.contains("video.twimg.com"))
                            ) {
                                capturedMediaUrl.set(reqUrl)
                                android.util.Log.i("SDWebView", "CAPTURED_MEDIA: ${reqUrl.take(220)}")
                            }
                        }
                        return super.shouldInterceptRequest(view, request)
                    }

                    override fun onPageFinished(view: WebView?, loadedUrl: String?) {
                        if (!pollingStarted && !settled) {
                            pollingStarted = true
                            mainHandler.postDelayed({ pollScript(0) }, 600L)
                        }
                    }
                }

                // Safety timeout in case onPageFinished never fires on slow redirects.
                mainHandler.postDelayed({
                    if (!pollingStarted && !settled) {
                        pollingStarted = true
                        pollScript(0)
                    }
                }, 4000L)

                cont.invokeOnCancellation {
                    mainHandler.post {
                        if (!settled) {
                            settled = true
                            cleanup()
                        }
                    }
                }

                webView.loadUrl(url)
            }
        }

    override suspend fun muxVideoAudio(
        videoPath: String,
        audioPath: String,
        outputPath: String,
    ) = withContext(Dispatchers.IO) {
        val outputFile = File(outputPath)
        outputFile.parentFile?.mkdirs()
        if (outputFile.exists()) outputFile.delete()

        val videoExtractor = MediaExtractor()
        val audioExtractor = MediaExtractor()
        var muxer: MediaMuxer? = null

        try {
            videoExtractor.setDataSource(videoPath)
            audioExtractor.setDataSource(audioPath)

            val videoTrackIndex = findTrackIndex(videoExtractor, "video/")
                ?: throw FfiException.Parse("Video file contains no video track")
            val audioTrackIndex = findTrackIndex(audioExtractor, "audio/")

            videoExtractor.selectTrack(videoTrackIndex)
            val videoFormat = videoExtractor.getTrackFormat(videoTrackIndex)

            muxer = MediaMuxer(outputPath, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
            if (videoFormat.containsKey(MediaFormat.KEY_ROTATION)) {
                val rotation = runCatching { videoFormat.getInteger(MediaFormat.KEY_ROTATION) }.getOrNull()
                if (rotation != null && (rotation == 0 || rotation == 90 || rotation == 180 || rotation == 270)) {
                    muxer.setOrientationHint(rotation)
                }
            }

            val videoDurationUs = if (videoFormat.containsKey(MediaFormat.KEY_DURATION)) {
                runCatching { videoFormat.getLong(MediaFormat.KEY_DURATION) }.getOrDefault(Long.MAX_VALUE)
            } else {
                Long.MAX_VALUE
            }

            val muxVideoTrack = muxer.addTrack(videoFormat)
            var audioFormat: MediaFormat? = null
            val muxAudioTrack = if (audioTrackIndex != null) {
                audioExtractor.selectTrack(audioTrackIndex)
                val fmt = audioExtractor.getTrackFormat(audioTrackIndex)
                audioFormat = fmt
                muxer.addTrack(fmt)
            } else {
                null
            }

            muxer.start()
            val maxVideoPts = copySamples(
                extractor = videoExtractor,
                format = videoFormat,
                muxer = muxer,
                trackIndex = muxVideoTrack,
                maxDurationUs = Long.MAX_VALUE,
            )
            if (muxAudioTrack != null && audioFormat != null) {
                val audioLimitUs = when {
                    maxVideoPts > 0L && videoDurationUs != Long.MAX_VALUE -> minOf(videoDurationUs, maxVideoPts + 100_000L)
                    maxVideoPts > 0L -> maxVideoPts + 100_000L
                    else -> videoDurationUs
                }
                copySamples(
                    extractor = audioExtractor,
                    format = audioFormat,
                    muxer = muxer,
                    trackIndex = muxAudioTrack,
                    maxDurationUs = audioLimitUs,
                )
            }
            muxer.stop()
        } catch (e: FfiException) {
            throw e
        } catch (e: Exception) {
            throw FfiException.Io("MediaMuxer failed: ${e.message}")
        } finally {
            runCatching { muxer?.release() }
            runCatching { videoExtractor.release() }
            runCatching { audioExtractor.release() }
        }
    }

    private fun findTrackIndex(extractor: MediaExtractor, mimePrefix: String): Int? {
        for (i in 0 until extractor.trackCount) {
            val mime = extractor.getTrackFormat(i).getString(MediaFormat.KEY_MIME) ?: continue
            if (mime.startsWith(mimePrefix)) return i
        }
        return null
    }

    private fun copySamples(
        extractor: MediaExtractor,
        format: MediaFormat,
        muxer: MediaMuxer,
        trackIndex: Int,
        maxDurationUs: Long,
    ): Long {
        val declaredMax = if (format.containsKey(MediaFormat.KEY_MAX_INPUT_SIZE)) {
            runCatching { format.getInteger(MediaFormat.KEY_MAX_INPUT_SIZE) }.getOrDefault(0)
        } else {
            0
        }
        var buffer = ByteBuffer.allocate(maxOf(2 * 1024 * 1024, declaredMax).coerceAtMost(16 * 1024 * 1024))
        val info = MediaCodec.BufferInfo()
        var lastPts = -1L

        while (true) {
            info.offset = 0
            val sampleSize = try {
                extractor.readSampleData(buffer, 0)
            } catch (_: IllegalArgumentException) {
                if (buffer.capacity() >= 16 * 1024 * 1024) throw IllegalArgumentException("Media sample exceeds 16 MB buffer")
                buffer = ByteBuffer.allocate((buffer.capacity() * 2).coerceAtMost(16 * 1024 * 1024))
                extractor.readSampleData(buffer, 0)
            }
            if (sampleSize < 0) break

            val rawPts = extractor.sampleTime
            if (rawPts < 0L) {
                extractor.advance()
                continue
            }
            if (maxDurationUs != Long.MAX_VALUE && rawPts > maxDurationUs) {
                break
            }
            val pts = if (lastPts >= 0L && rawPts <= lastPts) lastPts + 1L else rawPts
            lastPts = pts

            info.size = sampleSize
            info.presentationTimeUs = pts
            info.flags = if ((extractor.sampleFlags and MediaExtractor.SAMPLE_FLAG_SYNC) != 0) {
                MediaCodec.BUFFER_FLAG_KEY_FRAME
            } else {
                0
            }
            muxer.writeSampleData(trackIndex, buffer, info)
            extractor.advance()
        }
        return lastPts
    }

    companion object {
        const val DESKTOP_CHROME_UA =
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"

        val ALLOWED_WEB_SCHEMES = setOf("http", "https", "about", "blob", "data", "javascript")

        /**
         * Strips `; wv` and `Version/4.0 ` WebView markers so OAuth popups (e.g. Google Sign-In on X)
         * and anti-bot checks treat the WebView as standard Mobile Chrome.
         */
        fun sanitizeMobileUserAgent(defaultUa: String): String =
            defaultUa
                .replace(Regex(";\\s*wv\\b"), "")
                .replace(Regex("\\bVersion/\\d+\\.\\d+\\s*"), "")

        /**
         * Clears cookies and WebStorage origins for a specific platform's domains.
         */
        suspend fun clearSession(domains: List<String>) = withContext(Dispatchers.Main) {
            runCatching {
                val cookieManager = CookieManager.getInstance()
                val storage = WebStorage.getInstance()
                val normalizedDomains = domains.map { it.lowercase().trimStart('.') }.distinct()

                for (domain in normalizedDomains) {
                    val origins = listOf("https://$domain/", "https://www.$domain/", "https://m.$domain/")
                    for (origin in origins) {
                        val raw = cookieManager.getCookie(origin)
                        if (!raw.isNullOrBlank()) {
                            raw.split(';').forEach { entry ->
                                val eq = entry.indexOf('=')
                                if (eq > 0) {
                                    val name = entry.substring(0, eq).trim()
                                    if (name.isNotEmpty()) {
                                        expireCookie(cookieManager, origin, name, domain)
                                    }
                                }
                            }
                        }
                        storage.deleteOrigin(origin.trimEnd('/'))
                    }
                }
                cookieManager.flush()
            }
        }

        private fun expireCookie(
            cookieManager: CookieManager,
            origin: String,
            name: String,
            domain: String,
        ) {
            val expired = "Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/"
            cookieManager.setCookie(origin, "$name=; $expired")
            cookieManager.setCookie(origin, "$name=; $expired; Secure")
            cookieManager.setCookie(origin, "$name=; Domain=.$domain; $expired")
            cookieManager.setCookie(origin, "$name=; Domain=.$domain; $expired; Secure")
            cookieManager.setCookie(origin, "$name=; Domain=$domain; $expired")
            cookieManager.setCookie(origin, "$name=; Domain=$domain; $expired; Secure")
        }

        /**
         * Clears all cookies and WebStorage data across every platform.
         */
        suspend fun clearAllSessions() = withContext(Dispatchers.Main) {
            suspendCancellableCoroutine<Unit> { cont ->
                runCatching {
                    val cookieManager = CookieManager.getInstance()
                    WebStorage.getInstance().deleteAllData()
                    cookieManager.removeSessionCookies(null)
                    cookieManager.removeAllCookies {
                        cookieManager.flush()
                        if (cont.isActive) cont.resume(Unit)
                    }
                }.onFailure {
                    if (cont.isActive) cont.resume(Unit)
                }
            }
        }
    }
}
