package com.luhui.superdownloader

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.luhui.superdownloader.ui.BrandLogoMark
import com.luhui.superdownloader.ui.MediaCollectionCard
import com.luhui.superdownloader.ui.SdTheme
import com.luhui.superdownloader.ui.SuperDownloaderTheme
import com.luhui.superdownloader.ui.TaskRowCard
import uniffi.sd_ffi.FfiMediaCollection

/**
 * Translucent warm editorial bottom sheet invoked from Android's system Share Sheet (`ACTION_SEND`).
 */
class ShareReceiverActivity : ComponentActivity() {
    @OptIn(ExperimentalMaterial3Api::class)
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val repository = DownloadRepository.get(this)
        val sharedText = extractSharedText(intent)

        setContent {
            SuperDownloaderTheme {
                val c = SdTheme.colors
                var isParsing by remember { mutableStateOf(sharedText.isNotBlank()) }
                var parseError by remember { mutableStateOf<String?>(null) }
                var collection by remember { mutableStateOf<FfiMediaCollection?>(null) }
                val sessionTaskIds = remember { mutableStateListOf<String>() }
                val allTasks by repository.tasks.collectAsState()
                val sessionTasks = remember(allTasks, sessionTaskIds.size) {
                    val idSet = sessionTaskIds.toSet()
                    allTasks.filter { it.id in idSet }
                }

                LaunchedEffect(sharedText) {
                    if (sharedText.isBlank()) {
                        isParsing = false
                        return@LaunchedEffect
                    }
                    isParsing = true
                    parseError = null
                    collection = null
                    val result = repository.parseUrlIsolated(sharedText)
                    result.onSuccess {
                        collection = it
                    }.onFailure { err ->
                        parseError = err.message ?: repository.formatError(err)
                    }
                    isParsing = false
                }

                ModalBottomSheet(
                    onDismissRequest = { finish() },
                    containerColor = c.background,
                    shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .verticalScroll(rememberScrollState())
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
                            isParsing -> Surface(
                                color = c.card,
                                shape = RoundedCornerShape(20.dp),
                                border = BorderStroke(1.dp, c.border),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                    modifier = Modifier.padding(16.dp),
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
                            }
                            parseError != null -> Surface(
                                color = c.destructiveSoft,
                                shape = RoundedCornerShape(16.dp),
                                border = BorderStroke(1.dp, c.destructive.copy(alpha = 0.25f)),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(
                                    modifier = Modifier.padding(14.dp),
                                    verticalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    Text(
                                        text = parseError!!,
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = c.destructive,
                                    )
                                    val verifySite = LoginSite.detect(sharedText, parseError!!)
                                    if (verifySite != null) {
                                        Button(
                                            onClick = {
                                                val launch = Intent(
                                                    this@ShareReceiverActivity,
                                                    MainActivity::class.java,
                                                ).apply {
                                                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
                                                    putExtra(MainActivity.EXTRA_LOGIN_SITE_KEY, verifySite.platformKey)
                                                    putExtra(MainActivity.EXTRA_RETRY_URL, sharedText)
                                                }
                                                startActivity(launch)
                                                finish()
                                            },
                                            colors = ButtonDefaults.buttonColors(
                                                containerColor = c.primary,
                                                contentColor = c.primaryForeground,
                                            ),
                                            shape = RoundedCornerShape(12.dp),
                                            contentPadding = PaddingValues(vertical = 10.dp, horizontal = 14.dp),
                                            modifier = Modifier.fillMaxWidth(),
                                        ) {
                                            Text(
                                                text = "前往 SuperDownloader 完成 ${verifySite.shortName} 验证",
                                                style = MaterialTheme.typography.labelMedium,
                                                fontWeight = FontWeight.SemiBold,
                                            )
                                        }
                                    }
                                }
                            }
                            collection != null -> MediaCollectionCard(
                                collection = collection!!,
                                repository = repository,
                                onTasksStarted = { ids ->
                                    ids.forEach { id ->
                                        if (id !in sessionTaskIds) {
                                            sessionTaskIds.add(0, id)
                                        }
                                    }
                                },
                            )
                        }

                        sessionTasks.forEach { task ->
                            TaskRowCard(
                                task = task,
                                onCancel = { repository.cancelTask(task.id) },
                            )
                        }

                        Spacer(modifier = Modifier.height(16.dp))
                    }
                }
            }
        }
    }

    private fun extractSharedText(intent: Intent?): String {
        if (intent == null) return ""
        val extraText = intent.getStringExtra(Intent.EXTRA_TEXT)?.trim()
        if (!extraText.isNullOrEmpty()) return extraText
        val clipText = intent.clipData?.takeIf { it.itemCount > 0 }
            ?.getItemAt(0)
            ?.coerceToText(this)
            ?.toString()
            ?.trim()
        if (!clipText.isNullOrEmpty()) return clipText
        return intent.getStringExtra(Intent.EXTRA_SUBJECT)?.trim().orEmpty()
    }
}
