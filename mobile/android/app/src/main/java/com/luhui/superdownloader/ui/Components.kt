package com.luhui.superdownloader.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.luhui.superdownloader.AndroidDownloadTask
import com.luhui.superdownloader.AndroidPlatformBridge
import com.luhui.superdownloader.DownloadRepository
import com.luhui.superdownloader.R
import com.luhui.superdownloader.TaskUiState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.sd_ffi.FfiMediaCollection
import uniffi.sd_ffi.FfiMediaKind
import uniffi.sd_ffi.FfiMediaStream
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.URI
import java.net.URL

data class PlatformMeta(
    val label: String,
    val badgeBg: Color,
    val badgeFg: Color,
    val needsDarkBorder: Boolean = false,
)

fun platformMetaFor(platformOrUrl: String): PlatformMeta? {
    val lower = platformOrUrl.lowercase()
    return when {
        lower.contains("douyin") -> PlatformMeta("抖音", Color(0xFF1F1D1A), Color.White, needsDarkBorder = true)
        lower.contains("xiaohongshu") || lower.contains("xhslink") ->
            PlatformMeta("小红书", Color(0xFFFF2442), Color.White)
        lower.contains("twitter") || lower.contains("x.com") || lower == "x" ->
            PlatformMeta("X", Color(0xFF18181B), Color.White, needsDarkBorder = true)
        lower.contains("instagram") || lower.contains("instagr.am") ->
            PlatformMeta("Instagram", Color(0xFFE1306C), Color.White)
        lower.contains("reddit") || lower.contains("redd.it") ->
            PlatformMeta("Reddit", Color(0xFFFF4500), Color.White)
        lower.contains("zhihu") -> PlatformMeta("知乎", Color(0xFF0066FF), Color.White)
        lower == "direct" -> PlatformMeta("直链媒体", Color(0xFF2F7A52), Color.White)
        else -> null
    }
}

@Composable
fun BrandLogoMark(size: Dp = 30.dp) {
    Image(
        painter = painterResource(id = R.mipmap.ic_launcher),
        contentDescription = "SuperDownloader",
        modifier = Modifier
            .size(size)
            .clip(RoundedCornerShape(8.dp)),
        contentScale = ContentScale.Crop,
    )
}

@Composable
fun PlatformPill(meta: PlatformMeta) {
    val dark = isSystemInDarkTheme()
    val c = SdTheme.colors
    Surface(
        color = meta.badgeBg,
        shape = RoundedCornerShape(999.dp),
        border = if (meta.needsDarkBorder && dark) BorderStroke(1.dp, c.border) else null,
    ) {
        Text(
            text = meta.label,
            color = meta.badgeFg,
            style = MaterialTheme.typography.labelSmall,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            modifier = Modifier.padding(horizontal = 9.dp, vertical = 3.dp),
        )
    }
}

@Composable
fun StatusPill(text: String, bg: Color, fg: Color) {
    Surface(
        color = bg,
        shape = RoundedCornerShape(999.dp),
    ) {
        Text(
            text = text,
            color = fg,
            style = MaterialTheme.typography.labelSmall,
            fontWeight = FontWeight.Medium,
            modifier = Modifier.padding(horizontal = 9.dp, vertical = 4.dp),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * Desktop-inspired floating pill URL bar with auto-detected platform tag, paste chip, and terracotta CTA.
 */
@Composable
fun UrlPillInputBar(
    value: String,
    onValueChange: (String) -> Unit,
    isParsing: Boolean,
    onPasteClick: () -> Unit,
    onSubmit: () -> Unit,
) {
    val c = SdTheme.colors
    val detected = remember(value) { platformMetaFor(value) }

    Surface(
        color = c.card,
        shape = RoundedCornerShape(22.dp),
        border = BorderStroke(1.dp, c.border),
        shadowElevation = 2.dp,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(start = 16.dp, end = 10.dp, top = 12.dp, bottom = 10.dp)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Box(modifier = Modifier.weight(1f)) {
                    if (value.isEmpty()) {
                        Text(
                            text = "粘贴链接或抖音 / 小红书分享口令…",
                            style = MaterialTheme.typography.bodyMedium,
                            color = c.mutedForeground.copy(alpha = 0.78f),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    BasicTextField(
                        value = value,
                        onValueChange = onValueChange,
                        textStyle = MaterialTheme.typography.bodyMedium.copy(color = c.foreground),
                        cursorBrush = SolidColor(c.primary),
                        maxLines = 3,
                        keyboardOptions = KeyboardOptions(
                            keyboardType = KeyboardType.Uri,
                            imeAction = ImeAction.Go,
                        ),
                        keyboardActions = KeyboardActions(
                            onGo = {
                                if (value.isNotBlank() && !isParsing) {
                                    onSubmit()
                                }
                            },
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                Spacer(modifier = Modifier.width(8.dp))

                if (value.isNotEmpty() && !isParsing) {
                    IconButton(
                        onClick = { onValueChange("") },
                        modifier = Modifier.size(32.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Default.Clear,
                            contentDescription = "清空",
                            tint = c.mutedForeground,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }

                Surface(
                    color = if (value.isNotBlank() && !isParsing) c.primary else c.secondary,
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier
                        .size(42.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .clickable(enabled = value.isNotBlank() && !isParsing) { onSubmit() },
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        if (isParsing) {
                            CircularProgressIndicator(
                                color = c.primary,
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(18.dp),
                            )
                        } else {
                            Icon(
                                imageVector = Icons.AutoMirrored.Filled.ArrowForward,
                                contentDescription = "解析",
                                tint = if (value.isNotBlank()) c.primaryForeground else c.mutedForeground,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                    }
                }
            }

            Spacer(modifier = Modifier.height(10.dp))

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    if (detected != null) {
                        PlatformPill(detected)
                    } else {
                        Text(
                            text = "支持 抖音 · 小红书 · X · Instagram · Reddit · 知乎",
                            style = MaterialTheme.typography.labelSmall,
                            color = c.mutedForeground,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }

                Spacer(modifier = Modifier.width(8.dp))

                Surface(
                    color = c.muted,
                    shape = RoundedCornerShape(999.dp),
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .clickable(enabled = !isParsing) { onPasteClick() },
                ) {
                    Text(
                        text = "粘贴并解析",
                        style = MaterialTheme.typography.labelSmall,
                        color = c.foreground,
                        fontWeight = FontWeight.Medium,
                        modifier = Modifier.padding(horizontal = 11.dp, vertical = 5.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun PhotoPlaceholderGlyph(tint: Color, modifier: Modifier = Modifier) {
    Canvas(modifier = modifier) {
        val stroke = Stroke(width = size.minDimension * 0.1f)
        val inset = size.minDimension * 0.12f
        drawRoundRect(
            color = tint,
            topLeft = Offset(inset, inset * 1.3f),
            size = Size(size.width - inset * 2, size.height - inset * 2.6f),
            cornerRadius = CornerRadius(size.minDimension * 0.14f, size.minDimension * 0.14f),
            style = stroke,
        )
        drawCircle(
            color = tint,
            radius = size.minDimension * 0.08f,
            center = Offset(size.width * 0.36f, size.height * 0.38f),
        )
        val mountain = Path().apply {
            moveTo(inset * 1.4f, size.height - inset * 1.6f)
            lineTo(size.width * 0.48f, size.height * 0.54f)
            lineTo(size.width * 0.65f, size.height * 0.68f)
            lineTo(size.width * 0.77f, size.height * 0.58f)
            lineTo(size.width - inset * 1.4f, size.height - inset * 1.6f)
            close()
        }
        drawPath(mountain, color = tint)
    }
}

@Composable
fun RemoteThumbnail(
    url: String?,
    isVideo: Boolean,
    itemCount: Int = 1,
    proxy: String = "",
    modifier: Modifier = Modifier,
) {
    val c = SdTheme.colors
    var bitmap by remember(url, proxy) { mutableStateOf<Bitmap?>(null) }

    LaunchedEffect(url, proxy) {
        bitmap = null
        if (!url.isNullOrBlank()) {
            bitmap = withContext(Dispatchers.IO) {
                loadDownsampledThumbnail(url = url, proxyRaw = proxy, maxDimension = 360)
            }
        }
    }

    Box(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(c.muted)
            .border(1.dp, c.border, RoundedCornerShape(14.dp)),
        contentAlignment = Alignment.Center,
    ) {
        if (bitmap != null) {
            Image(
                bitmap = bitmap!!.asImageBitmap(),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            Box(
                modifier = Modifier
                    .size(34.dp)
                    .clip(CircleShape)
                    .background(c.primarySoft),
                contentAlignment = Alignment.Center,
            ) {
                if (isVideo) {
                    Icon(
                        imageVector = Icons.Default.PlayArrow,
                        contentDescription = null,
                        tint = c.primary,
                        modifier = Modifier.size(20.dp),
                    )
                } else {
                    PhotoPlaceholderGlyph(
                        tint = c.primary,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }

        if (isVideo && bitmap != null) {
            Box(
                modifier = Modifier
                    .size(30.dp)
                    .clip(CircleShape)
                    .background(Color.Black.copy(alpha = 0.55f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Default.PlayArrow,
                    contentDescription = null,
                    tint = Color.White,
                    modifier = Modifier.size(18.dp),
                )
            }
        }

        if (itemCount > 1) {
            Surface(
                color = Color.Black.copy(alpha = 0.65f),
                shape = RoundedCornerShape(6.dp),
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(5.dp),
            ) {
                Text(
                    text = "$itemCount 项",
                    color = Color.White,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(horizontal = 5.dp, vertical = 2.dp),
                )
            }
        }
    }
}

private fun parseJavaProxy(raw: String): Proxy? {
    val trimmed = raw.trim()
    if (trimmed.isEmpty()) return null
    val normalized = if ("://" in trimmed) trimmed else "http://$trimmed"
    return runCatching {
        val uri = URI(normalized)
        val host = uri.host ?: return null
        val port = uri.port
        if (port <= 0) return null
        val type = when (uri.scheme?.lowercase()) {
            "socks", "socks4", "socks5", "socks5h" -> Proxy.Type.SOCKS
            else -> Proxy.Type.HTTP
        }
        Proxy(type, InetSocketAddress(host, port))
    }.getOrNull()
}

private fun loadDownsampledThumbnail(url: String, proxyRaw: String, maxDimension: Int): Bitmap? =
    runCatching {
        val javaProxy = parseJavaProxy(proxyRaw)
        var currentUrl = url
        var conn: HttpURLConnection? = null
        try {
            repeat(4) {
                val parsed = URL(currentUrl)
                val nextConn = (if (javaProxy != null) {
                    parsed.openConnection(javaProxy)
                } else {
                    parsed.openConnection()
                }) as HttpURLConnection
                nextConn.instanceFollowRedirects = false
                nextConn.connectTimeout = 8_000
                nextConn.readTimeout = 8_000
                nextConn.setRequestProperty("User-Agent", AndroidPlatformBridge.DESKTOP_CHROME_UA)
                val lower = currentUrl.lowercase()
                when {
                    lower.contains("xhscdn") -> nextConn.setRequestProperty("Referer", "https://www.xiaohongshu.com/")
                    lower.contains("douyinpic") || lower.contains("byteimg") ->
                        nextConn.setRequestProperty("Referer", "https://www.douyin.com/")
                    lower.contains("cdninstagram") || lower.contains("fbcdn") ->
                        nextConn.setRequestProperty("Referer", "https://www.instagram.com/")
                    lower.contains("zhimg") -> nextConn.setRequestProperty("Referer", "https://www.zhihu.com/")
                }
                val status = nextConn.responseCode
                if (status in 300..399) {
                    val loc = nextConn.getHeaderField("Location")
                    nextConn.disconnect()
                    if (loc.isNullOrBlank()) return null
                    currentUrl = URL(parsed, loc).toString()
                } else {
                    conn = nextConn
                    return@repeat
                }
            }

            val activeConn = conn ?: return null
            if (activeConn.responseCode !in 200..299) return null
            val bytes = activeConn.inputStream.use { input ->
                val out = ByteArrayOutputStream()
                val buf = ByteArray(16 * 1024)
                var total = 0
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    total += n
                    if (total > 8 * 1024 * 1024) break
                    out.write(buf, 0, n)
                }
                out.toByteArray()
            }
            if (bytes.isEmpty()) return null

            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
            var sampleSize = 1
            if (bounds.outWidth > maxDimension || bounds.outHeight > maxDimension) {
                var halfW = bounds.outWidth / 2
                var halfH = bounds.outHeight / 2
                while ((halfW / sampleSize) >= maxDimension && (halfH / sampleSize) >= maxDimension) {
                    sampleSize *= 2
                }
            }
            val decodeOpts = BitmapFactory.Options().apply { inSampleSize = sampleSize }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, decodeOpts)
        } finally {
            conn?.disconnect()
        }
    }.getOrNull()

/**
 * Desktop-faithful Media Preview Card: Thumbnail + Platform Pill + Primary Terracotta CTA + Expandable stream picker.
 */
@Composable
fun MediaCollectionCard(
    collection: FfiMediaCollection,
    repository: DownloadRepository,
    onTasksStarted: (List<String>) -> Unit = {},
) {
    val c = SdTheme.colors
    val proxy by repository.proxy.collectAsState()
    var expanded by remember(collection.id) { mutableStateOf(false) }
    val firstItem = collection.items.firstOrNull()
    val firstStream = firstItem?.streams?.firstOrNull()
    val meta = platformMetaFor(collection.platform) ?: PlatformMeta(
        collection.platform.uppercase(),
        c.secondary,
        c.foreground,
    )
    val isMulti = collection.items.size > 1
    val totalStreams = collection.items.sumOf { it.streams.size }

    Surface(
        color = c.card,
        shape = RoundedCornerShape(22.dp),
        border = BorderStroke(1.dp, c.border),
        shadowElevation = 1.dp,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(14.dp),
                verticalAlignment = Alignment.Top,
            ) {
                RemoteThumbnail(
                    url = collection.thumbnail ?: firstItem?.thumbnail,
                    isVideo = firstItem?.kind == FfiMediaKind.VIDEO,
                    itemCount = collection.items.size,
                    proxy = proxy,
                    modifier = Modifier.size(width = 96.dp, height = 74.dp),
                )

                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        PlatformPill(meta)
                        if (firstItem?.kind == FfiMediaKind.LIVE_PHOTO) {
                            StatusPill("实况图", c.warningSoft, c.warning)
                        }
                    }

                    Text(
                        text = collection.title,
                        style = MaterialTheme.typography.titleMedium,
                        color = c.foreground,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )

                    val subtitle = buildList {
                        collection.author?.takeIf { it.isNotBlank() }?.let { add("@$it") }
                        if (isMulti) {
                            add("共 ${collection.items.size} 项媒体")
                        } else if (firstStream != null) {
                            add(streamSummary(firstStream))
                        }
                    }.joinToString(" · ")

                    if (subtitle.isNotBlank()) {
                        Text(
                            text = subtitle,
                            style = MaterialTheme.typography.bodySmall,
                            color = c.mutedForeground,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }

            // Primary terracotta CTA button matching Desktop's bold full-width action
            Button(
                onClick = {
                    if (isMulti) {
                        val ids = repository.downloadAll(collection)
                        if (ids.isNotEmpty()) onTasksStarted(ids)
                    } else if (firstItem != null && firstStream != null) {
                        val id = repository.downloadItem(firstItem, firstStream, collection)
                        onTasksStarted(listOf(id))
                    }
                },
                colors = ButtonDefaults.buttonColors(
                    containerColor = c.primary,
                    contentColor = c.primaryForeground,
                ),
                shape = RoundedCornerShape(14.dp),
                contentPadding = PaddingValues(vertical = 13.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = if (isMulti) {
                        "下载全部 (${collection.items.size} 项) 到相册"
                    } else if (firstItem?.kind == FfiMediaKind.VIDEO) {
                        "下载最高画质到相册"
                    } else {
                        "保存原图到相册"
                    },
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.SemiBold,
                )
            }

            if (isMulti || totalStreams > 1) {
                Column {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .clickable { expanded = !expanded }
                            .padding(vertical = 4.dp, horizontal = 2.dp),
                    ) {
                        Text(
                            text = if (isMulti) "选择单项媒体 (${collection.items.size})" else "更多画质选项 ($totalStreams)",
                            style = MaterialTheme.typography.labelMedium,
                            color = c.mutedForeground,
                        )
                        Spacer(modifier = Modifier.width(4.dp))
                        Icon(
                            imageVector = if (expanded) Icons.Default.KeyboardArrowUp else Icons.Default.KeyboardArrowDown,
                            contentDescription = null,
                            tint = c.mutedForeground,
                            modifier = Modifier.size(18.dp),
                        )
                    }

                    AnimatedVisibility(visible = expanded) {
                        Column(
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.padding(top = 8.dp),
                        ) {
                            HorizontalDivider(color = c.border)
                            collection.items.forEach { item ->
                                item.streams.forEach { stream ->
                                    val kindLabel = when (item.kind) {
                                        FfiMediaKind.VIDEO -> "视频"
                                        FfiMediaKind.IMAGE -> "图片"
                                        FfiMediaKind.LIVE_PHOTO -> "实况图"
                                    }
                                    Surface(
                                        color = c.muted,
                                        shape = RoundedCornerShape(12.dp),
                                        border = BorderStroke(1.dp, c.border),
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(12.dp))
                                            .clickable {
                                                val id = repository.downloadItem(item, stream, collection)
                                                onTasksStarted(listOf(id))
                                            },
                                    ) {
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                                        ) {
                                            Column(modifier = Modifier.weight(1f)) {
                                                Text(
                                                    text = if (isMulti) {
                                                        "$kindLabel #${item.index}"
                                                    } else {
                                                        stream.label?.takeIf { it.isNotBlank() } ?: kindLabel
                                                    },
                                                    style = MaterialTheme.typography.labelMedium,
                                                    color = c.foreground,
                                                    fontWeight = FontWeight.SemiBold,
                                                )
                                                Text(
                                                    text = streamSummary(stream),
                                                    style = MaterialTheme.typography.labelSmall,
                                                    color = c.mutedForeground,
                                                )
                                            }
                                            StatusPill("下载", c.primarySoft, c.primary)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun TaskRowCard(
    task: AndroidDownloadTask,
    onCancel: () -> Unit,
) {
    val c = SdTheme.colors
    Surface(
        color = c.card,
        shape = RoundedCornerShape(18.dp),
        border = BorderStroke(1.dp, c.border),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                when (task.state) {
                    TaskUiState.Completed -> Icon(
                        imageVector = Icons.Default.CheckCircle,
                        contentDescription = null,
                        tint = c.success,
                        modifier = Modifier.size(20.dp),
                    )
                    TaskUiState.Downloading, TaskUiState.Saving -> CircularProgressIndicator(
                        color = c.primary,
                        strokeWidth = 2.dp,
                        modifier = Modifier.size(18.dp),
                    )
                    else -> Box(
                        modifier = Modifier
                            .size(10.dp)
                            .clip(CircleShape)
                            .background(if (task.state is TaskUiState.Failed) c.destructive else c.mutedForeground),
                    )
                }

                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = task.title,
                        style = MaterialTheme.typography.titleSmall,
                        color = c.foreground,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    val detail = buildString {
                        append(platformMetaFor(task.platform)?.label ?: task.platform.uppercase())
                        if (task.downloadedBytes > 0) {
                            append(" · ")
                            append(formatSize(task.downloadedBytes))
                            if (task.totalBytes > 0) {
                                append(" / ")
                                append(formatSize(task.totalBytes))
                            }
                        }
                        if (task.state is TaskUiState.Downloading && task.speedBps > 0.0) {
                            append(" · ")
                            append(formatSize(task.speedBps.toLong()))
                            append("/s")
                        }
                    }
                    Text(
                        text = detail,
                        style = MaterialTheme.typography.bodySmall,
                        color = c.mutedForeground,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                when (task.state) {
                    TaskUiState.Downloading -> {
                        val badgeLabel = if (task.totalBytes > 0) {
                            "${(task.progress * 100).toInt()}%"
                        } else {
                            "下载中"
                        }
                        StatusPill(badgeLabel, c.primarySoft, c.primary)
                        IconButton(onClick = onCancel, modifier = Modifier.size(28.dp)) {
                            Icon(
                                imageVector = Icons.Default.Clear,
                                contentDescription = "取消",
                                tint = c.mutedForeground,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                    TaskUiState.Saving -> StatusPill("入相册…", c.warningSoft, c.warning)
                    TaskUiState.Completed -> StatusPill("已入相册", c.successSoft, c.success)
                    TaskUiState.Cancelled -> StatusPill("已取消", c.muted, c.mutedForeground)
                    is TaskUiState.Failed -> StatusPill("失败", c.destructiveSoft, c.destructive)
                }
            }

            if (task.state is TaskUiState.Downloading) {
                val barModifier = Modifier
                    .fillMaxWidth()
                    .height(5.dp)
                    .clip(RoundedCornerShape(999.dp))
                if (task.totalBytes > 0) {
                    LinearProgressIndicator(
                        progress = { task.progress },
                        color = c.primary,
                        trackColor = c.secondary,
                        modifier = barModifier,
                    )
                } else {
                    LinearProgressIndicator(
                        color = c.primary,
                        trackColor = c.secondary,
                        modifier = barModifier,
                    )
                }
            } else if (task.state is TaskUiState.Failed) {
                Text(
                    text = task.state.reason,
                    style = MaterialTheme.typography.bodySmall,
                    color = c.destructive,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

private fun streamSummary(stream: FfiMediaStream): String = buildList {
    stream.label?.takeIf { it.isNotBlank() }?.let { add(it) }
    val w = stream.width
    val h = stream.height
    if (w != null && h != null) add("${w}×${h}")
    add(stream.ext.uppercase())
    if (stream.isHls) add("HLS")
    stream.filesize?.let { if (it > 0u) add(formatSize(it.toLong())) }
}.joinToString(" · ")

private fun formatSize(bytes: Long): String = when {
    bytes >= 1024L * 1024L -> String.format("%.1f MB", bytes / (1024.0 * 1024.0))
    bytes >= 1024L -> String.format("%.0f KB", bytes / 1024.0)
    else -> "$bytes B"
}
