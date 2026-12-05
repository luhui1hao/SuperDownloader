package com.luhui.superdownloader

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.luhui.superdownloader.ui.BrandLogoMark
import com.luhui.superdownloader.ui.MediaCollectionCard
import com.luhui.superdownloader.ui.SdTheme
import com.luhui.superdownloader.ui.SuperDownloaderTheme
import com.luhui.superdownloader.ui.TaskRowCard

/**
 * Translucent warm editorial bottom sheet invoked from Android's system Share Sheet (`ACTION_SEND`).
 */
class ShareReceiverActivity : ComponentActivity() {
    @OptIn(ExperimentalMaterial3Api::class)
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val repository = DownloadRepository.get(this)
        val sharedText = intent?.getStringExtra(Intent.EXTRA_TEXT).orEmpty()

        setContent {
            SuperDownloaderTheme {
                val c = SdTheme.colors
                val isParsing by repository.isParsing.collectAsState()
                val error by repository.parseError.collectAsState()
                val collection by repository.parsed.collectAsState()
                val tasks by repository.tasks.collectAsState()

                LaunchedEffect(sharedText) {
                    if (sharedText.isNotBlank()) {
                        repository.parseUrl(sharedText)
                    }
                }

                ModalBottomSheet(
                    onDismissRequest = { finish() },
                    containerColor = c.background,
                    shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            BrandLogoMark(size = 24.dp)
                            Text(
                                text = "SuperDownloader",
                                style = MaterialTheme.typography.titleMedium,
                                color = c.foreground,
                            )
                        }

                        when {
                            sharedText.isBlank() -> Text(
                                text = "分享内容中未找到有效链接",
                                style = MaterialTheme.typography.bodyMedium,
                                color = c.mutedForeground,
                            )
                            isParsing -> Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                                modifier = Modifier.padding(vertical = 18.dp),
                            ) {
                                CircularProgressIndicator(
                                    color = c.primary,
                                    strokeWidth = 2.5.dp,
                                    modifier = Modifier.size(22.dp),
                                )
                                Text(
                                    text = "正在解析媒体链接…",
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = c.mutedForeground,
                                )
                            }
                            error != null -> Text(
                                text = error!!,
                                style = MaterialTheme.typography.bodyMedium,
                                color = c.destructive,
                                modifier = Modifier.padding(vertical = 8.dp),
                            )
                            collection != null -> MediaCollectionCard(
                                collection = collection!!,
                                repository = repository,
                            )
                        }

                        tasks.firstOrNull()?.let { latest ->
                            TaskRowCard(
                                task = latest,
                                onCancel = { repository.cancelTask(latest.id) },
                            )
                        }

                        Spacer(modifier = Modifier.height(12.dp))
                    }
                }
            }
        }
    }
}
