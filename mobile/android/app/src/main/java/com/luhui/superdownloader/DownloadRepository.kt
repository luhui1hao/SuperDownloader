package com.luhui.superdownloader

import android.content.Context
import android.os.SystemClock
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.sd_ffi.FfiDownloadProgress
import uniffi.sd_ffi.FfiException
import uniffi.sd_ffi.FfiMediaCollection
import uniffi.sd_ffi.FfiMediaItem
import uniffi.sd_ffi.FfiMediaKind
import uniffi.sd_ffi.FfiMediaStream
import uniffi.sd_ffi.FfiProgressListener
import uniffi.sd_ffi.SdClient
import java.io.File
import java.util.UUID
import java.util.concurrent.atomic.AtomicLong

sealed interface TaskUiState {
    data object Downloading : TaskUiState
    data object Saving : TaskUiState
    data object Completed : TaskUiState
    data object Cancelled : TaskUiState
    data class Failed(val reason: String) : TaskUiState
}

data class AndroidDownloadTask(
    val id: String,
    val title: String,
    val platform: String,
    val kind: FfiMediaKind,
    val downloadedBytes: Long = 0,
    val totalBytes: Long = 0,
    val speedBps: Double = 0.0,
    val state: TaskUiState = TaskUiState.Downloading,
) {
    val progress: Float
        get() = if (totalBytes > 0) (downloadedBytes.toFloat() / totalBytes).coerceIn(0f, 1f) else 0f
}

class DownloadRepository private constructor(private val appContext: Context) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val prefs = appContext.getSharedPreferences("super_downloader", Context.MODE_PRIVATE)
    private val client = SdClient(AndroidPlatformBridge(appContext))
    private val lastNotificationAtMs = AtomicLong(0L)

    private val _inputUrl = MutableStateFlow("")
    val inputUrl: StateFlow<String> = _inputUrl.asStateFlow()

    private val _parsed = MutableStateFlow<FfiMediaCollection?>(null)
    val parsed: StateFlow<FfiMediaCollection?> = _parsed.asStateFlow()

    private val _isParsing = MutableStateFlow(false)
    val isParsing: StateFlow<Boolean> = _isParsing.asStateFlow()

    private val _parseError = MutableStateFlow<String?>(null)
    val parseError: StateFlow<String?> = _parseError.asStateFlow()

    private val _tasks = MutableStateFlow<List<AndroidDownloadTask>>(emptyList())
    val tasks: StateFlow<List<AndroidDownloadTask>> = _tasks.asStateFlow()

    private val _proxy = MutableStateFlow(prefs.getString("proxy", "") ?: "")
    val proxy: StateFlow<String> = _proxy.asStateFlow()

    init {
        val initialProxy = _proxy.value
        if (initialProxy.isNotBlank()) {
            scope.launch { client.setProxy(initialProxy.trim()) }
        }
    }

    fun setInputUrl(value: String) {
        _inputUrl.value = value
    }

    fun setProxy(value: String) {
        _proxy.value = value
        prefs.edit().putString("proxy", value).apply()
        scope.launch { client.setProxy(value.trim()) }
    }

    fun parseUrl(rawUrl: String) {
        val trimmed = rawUrl.trim()
        if (trimmed.isEmpty()) return
        _inputUrl.value = trimmed
        scope.launch {
            _isParsing.value = true
            _parseError.value = null
            _parsed.value = null
            try {
                _parsed.value = client.parseUrl(trimmed)
            } catch (e: Throwable) {
                _parseError.value = formatError(e)
            } finally {
                _isParsing.value = false
            }
        }
    }

    /**
     * Parses a URL independently without overwriting the main screen's state
     * (used by [ShareReceiverActivity] so share-sheet parsing never clobbers [MainActivity]).
     */
    suspend fun parseUrlIsolated(rawUrl: String): Result<FfiMediaCollection> {
        val trimmed = rawUrl.trim()
        if (trimmed.isEmpty()) {
            return Result.failure(IllegalArgumentException("分享内容中未找到有效链接"))
        }
        return try {
            Result.success(client.parseUrl(trimmed))
        } catch (e: CancellationException) {
            throw e
        } catch (e: Throwable) {
            Result.failure(RuntimeException(formatError(e), e))
        }
    }

    fun downloadItem(
        item: FfiMediaItem,
        stream: FfiMediaStream,
        collection: FfiMediaCollection,
    ): String {
        val taskId = UUID.randomUUID().toString()
        val displayTitle = if (collection.items.size > 1) {
            "${collection.title} (#${item.index})"
        } else {
            collection.title
        }
        val safeTitle = sanitizeFilename(
            if (collection.items.size > 1) "${collection.title}_${item.index}" else collection.title
        )
        val newTask = AndroidDownloadTask(
            id = taskId,
            title = displayTitle,
            platform = collection.platform,
            kind = item.kind,
        )
        _tasks.update { listOf(newTask) + it }
        refreshForegroundNotification(displayTitle, -1, force = true)

        scope.launch {
            val tempFile = File(appContext.cacheDir, "$taskId.${stream.ext}")
            val listener = object : FfiProgressListener {
                override fun onProgress(progress: FfiDownloadProgress) {
                    val dl = progress.downloadedBytes.toLong()
                    val tot = progress.totalBytes.toLong()
                    val speed = progress.bytesPerSecond
                    _tasks.update { list ->
                        list.map {
                            if (it.id == progress.taskId) {
                                it.copy(downloadedBytes = dl, totalBytes = tot, speedBps = speed)
                            } else {
                                it
                            }
                        }
                    }
                    val pct = if (tot > 0) ((dl * 100) / tot).toInt().coerceIn(0, 100) else -1
                    refreshForegroundNotification(displayTitle, pct, force = false)
                }
            }

            try {
                client.downloadStream(taskId, stream, tempFile.absolutePath, listener)
                updateTaskState(taskId, TaskUiState.Saving)

                MediaStoreSaver.saveToGallery(
                    context = appContext,
                    sourceFile = tempFile,
                    displayName = safeTitle,
                    ext = stream.ext,
                    isVideo = item.kind == FfiMediaKind.VIDEO,
                )

                // If Live Photo includes a companion motion video, save it alongside as MP4.
                val liveVideoUrl = item.livePhotoVideoUrl
                if (item.kind == FfiMediaKind.LIVE_PHOTO && !liveVideoUrl.isNullOrBlank()) {
                    val liveTemp = File(appContext.cacheDir, "${taskId}_live.mp4")
                    val liveStream = FfiMediaStream(
                        id = "live-video",
                        url = liveVideoUrl,
                        audioUrl = null,
                        ext = "mp4",
                        width = null,
                        height = null,
                        fps = null,
                        filesize = null,
                        duration = null,
                        bitrate = null,
                        label = null,
                        vcodec = null,
                        acodec = null,
                        isHls = false,
                        httpHeaders = stream.httpHeaders,
                    )
                    try {
                        client.downloadStream("${taskId}_live", liveStream, liveTemp.absolutePath, null)
                        MediaStoreSaver.saveToGallery(
                            context = appContext,
                            sourceFile = liveTemp,
                            displayName = "${safeTitle}_live",
                            ext = "mp4",
                            isVideo = true,
                        )
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: FfiException.Cancelled) {
                        throw e
                    } catch (_: Throwable) {
                        // Still photo already saved; ignore companion video failures gracefully.
                    } finally {
                        liveTemp.delete()
                    }
                }

                updateTaskState(taskId, TaskUiState.Completed)
            } catch (_: FfiException.Cancelled) {
                updateTaskState(taskId, TaskUiState.Cancelled)
            } catch (e: CancellationException) {
                updateTaskState(taskId, TaskUiState.Cancelled)
                throw e
            } catch (e: Throwable) {
                updateTaskState(taskId, TaskUiState.Failed(formatError(e)))
            } finally {
                tempFile.delete()
                refreshForegroundNotification(displayTitle, -1, force = true)
            }
        }
        return taskId
    }

    fun downloadAll(collection: FfiMediaCollection): List<String> {
        val ids = mutableListOf<String>()
        collection.items.forEach { item ->
            item.streams.firstOrNull()?.let { best ->
                ids += downloadItem(item, best, collection)
            }
        }
        return ids
    }

    fun cancelTask(taskId: String) {
        scope.launch {
            client.cancelTask(taskId)
            client.cancelTask("${taskId}_live")
        }
    }

    private fun updateTaskState(taskId: String, state: TaskUiState) {
        _tasks.update { list ->
            list.map { if (it.id == taskId) it.copy(state = state) else it }
        }
    }

    private fun refreshForegroundNotification(title: String, progress: Int, force: Boolean) {
        val now = SystemClock.elapsedRealtime()
        if (!force) {
            val prev = lastNotificationAtMs.get()
            if (now - prev < 350L) return
            if (!lastNotificationAtMs.compareAndSet(prev, now)) return
        } else {
            lastNotificationAtMs.set(now)
        }
        val active = _tasks.value.count {
            it.state is TaskUiState.Downloading || it.state is TaskUiState.Saving
        }
        runCatching {
            DownloadForegroundService.update(appContext, title, progress, active)
        }
    }

    fun formatError(e: Throwable): String = when (e) {
        is FfiException.InvalidUrl -> e.reason
        is FfiException.Unsupported -> e.reason
        is FfiException.AuthRequired -> e.reason
        is FfiException.Network -> e.reason
        is FfiException.Parse -> e.reason
        is FfiException.Io -> e.reason
        is FfiException.Cancelled -> "已取消"
        else -> e.message?.removePrefix("reason=") ?: "操作失败"
    }

    private fun sanitizeFilename(raw: String): String =
        raw.replace(Regex("[\\\\/:*?\"<>|\\s]+"), "_").take(64).ifBlank { "SuperDownloader" }

    companion object {
        @Volatile
        private var instance: DownloadRepository? = null

        fun get(context: Context): DownloadRepository =
            instance ?: synchronized(this) {
                instance ?: DownloadRepository(context.applicationContext).also { instance = it }
            }
    }
}
