package com.luhui.superdownloader

import android.annotation.SuppressLint
import android.content.Context
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaMuxer
import android.os.Handler
import android.os.Looper
import android.webkit.CookieManager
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
        CookieManager.getInstance().getCookie(url)?.takeIf { it.isNotBlank() }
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
                // Use Desktop Chrome UA for desktop web player pages (e.g., www.douyin.com/video/...),
                // otherwise strip "; wv" so mobile sites treat it as normal Mobile Chrome.
                if (url.contains("www.douyin.com/video/") || url.contains("www.douyin.com/note/")) {
                    webView.settings.userAgentString =
                        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
                    webView.layout(0, 0, 1280, 720)
                } else {
                    val defaultUa = webView.settings.userAgentString
                    webView.settings.userAgentString = defaultUa.replace("; wv)", ")")
                    webView.layout(0, 0, 390, 844)
                }
                CookieManager.getInstance().setAcceptThirdPartyCookies(webView, true)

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

                fun cleanupAndFinish(result: String) {
                    if (settled) return
                    settled = true
                    mainHandler.removeCallbacksAndMessages(null)
                    webView.stopLoading()
                    webView.destroy()
                    if (cont.isActive) cont.resume(result)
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

                    override fun shouldInterceptRequest(
                        view: WebView?,
                        request: android.webkit.WebResourceRequest?,
                    ): android.webkit.WebResourceResponse? {
                        val reqUrl = request?.url?.toString()
                        if (reqUrl != null) {
                            val lower = reqUrl.lowercase()
                            if (lower.contains("/aweme/v1/web/aweme/detail/")) {
                                mainHandler.post { webView.evaluateJavascript(networkHookJs, null) }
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
                            mainHandler.removeCallbacksAndMessages(null)
                            webView.stopLoading()
                            webView.destroy()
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
            val muxVideoTrack = muxer.addTrack(videoFormat)
            val muxAudioTrack = if (audioTrackIndex != null) {
                audioExtractor.selectTrack(audioTrackIndex)
                muxer.addTrack(audioExtractor.getTrackFormat(audioTrackIndex))
            } else {
                null
            }

            muxer.start()
            copySamples(videoExtractor, muxer, muxVideoTrack)
            if (muxAudioTrack != null) {
                copySamples(audioExtractor, muxer, muxAudioTrack)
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
            val mime = extractor.getTrackFormat(i).getString(android.media.MediaFormat.KEY_MIME) ?: continue
            if (mime.startsWith(mimePrefix)) return i
        }
        return null
    }

    private fun copySamples(extractor: MediaExtractor, muxer: MediaMuxer, trackIndex: Int) {
        val buffer = ByteBuffer.allocate(1024 * 1024)
        val info = MediaCodec.BufferInfo()
        while (true) {
            info.offset = 0
            info.size = extractor.readSampleData(buffer, 0)
            if (info.size < 0) break
            info.presentationTimeUs = extractor.sampleTime
            info.flags = extractor.sampleFlags
            muxer.writeSampleData(trackIndex, buffer, info)
            extractor.advance()
        }
    }
}
