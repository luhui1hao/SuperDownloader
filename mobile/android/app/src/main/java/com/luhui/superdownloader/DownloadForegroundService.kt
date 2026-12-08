package com.luhui.superdownloader

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import java.lang.ref.WeakReference

/**
 * Foreground Service keeping active media downloads alive when the user switches back
 * to Xiaohongshu / X / Douyin while downloads finish in the background.
 */
class DownloadForegroundService : Service() {

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        ensureNotificationChannel(this)
        val title = intent?.getStringExtra(EXTRA_TITLE) ?: "SuperDownloader"
        val progress = intent?.getIntExtra(EXTRA_PROGRESS, -1) ?: -1
        val activeCount = intent?.getIntExtra(EXTRA_ACTIVE_COUNT, 1) ?: 1

        // Android 12+ requires every startForegroundService() invocation to call startForeground()
        // before stopping, otherwise ForegroundServiceDidNotStartInTimeException is thrown.
        val notification = buildNotification(this, title, progress, activeCount.coerceAtLeast(1))
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }

        val shouldStop = synchronized(stateLock) {
            activeInstance = WeakReference(this)
            isRunning = true
            startRequested = false
            pendingStop || activeCount <= 0
        }

        if (shouldStop) {
            stopAndReset()
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        synchronized(stateLock) {
            if (activeInstance?.get() === this) {
                activeInstance = null
            }
            isRunning = false
            startRequested = false
            pendingStop = false
        }
        super.onDestroy()
    }

    private fun stopAndReset() {
        synchronized(stateLock) {
            isRunning = false
            startRequested = false
            pendingStop = false
            if (activeInstance?.get() === this) {
                activeInstance = null
            }
        }
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    companion object {
        private const val CHANNEL_ID = "super_downloader_progress"
        private const val NOTIFICATION_ID = 1001
        private const val EXTRA_TITLE = "title"
        private const val EXTRA_PROGRESS = "progress"
        private const val EXTRA_ACTIVE_COUNT = "active_count"

        private val stateLock = Any()
        private var activeInstance: WeakReference<DownloadForegroundService>? = null
        private var isRunning = false
        private var startRequested = false
        private var pendingStop = false

        private fun ensureNotificationChannel(context: Context) {
            val manager = context.getSystemService(NotificationManager::class.java) ?: return
            if (manager.getNotificationChannel(CHANNEL_ID) == null) {
                val channel = NotificationChannel(
                    CHANNEL_ID,
                    "媒体下载进度",
                    NotificationManager.IMPORTANCE_LOW,
                )
                manager.createNotificationChannel(channel)
            }
        }

        private fun buildNotification(
            context: Context,
            title: String,
            progress: Int,
            activeCount: Int,
        ): Notification {
            val builder = NotificationCompat.Builder(context, CHANNEL_ID)
                .setSmallIcon(android.R.drawable.stat_sys_download)
                .setContentTitle("正在下载 ($activeCount 个任务)")
                .setContentText(title)
                .setOngoing(true)
                .setOnlyAlertOnce(true)

            if (progress in 0..100) {
                builder.setProgress(100, progress, false)
            } else {
                builder.setProgress(0, 0, true)
            }
            return builder.build()
        }

        fun update(context: Context, title: String, progress: Int, activeCount: Int) {
            val appContext = context.applicationContext
            if (activeCount <= 0) {
                val runningService: DownloadForegroundService? = synchronized(stateLock) {
                    if (isRunning) {
                        pendingStop = false
                        activeInstance?.get()
                    } else if (startRequested) {
                        // Wait for onStartCommand to satisfy startForeground() before stopping.
                        pendingStop = true
                        null
                    } else {
                        null
                    }
                }
                runningService?.stopAndReset()
                return
            }

            val needStartService = synchronized(stateLock) {
                pendingStop = false
                if (isRunning) {
                    false
                } else if (!startRequested) {
                    startRequested = true
                    true
                } else {
                    false
                }
            }

            if (needStartService) {
                val intent = Intent(appContext, DownloadForegroundService::class.java).apply {
                    putExtra(EXTRA_TITLE, title)
                    putExtra(EXTRA_PROGRESS, progress)
                    putExtra(EXTRA_ACTIVE_COUNT, activeCount)
                }
                runCatching {
                    appContext.startForegroundService(intent)
                }.onFailure {
                    synchronized(stateLock) {
                        startRequested = false
                        pendingStop = false
                    }
                }
            } else {
                // Service is already active (or starting); update notification directly via NotificationManager
                // without issuing repeated startForegroundService() IPC calls.
                runCatching {
                    ensureNotificationChannel(appContext)
                    val manager = appContext.getSystemService(NotificationManager::class.java)
                    manager?.notify(
                        NOTIFICATION_ID,
                        buildNotification(appContext, title, progress, activeCount),
                    )
                }
            }
        }
    }
}
