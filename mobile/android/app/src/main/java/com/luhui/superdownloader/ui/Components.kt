package com.luhui.superdownloader.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.heightIn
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
import androidx.compose.material.icons.filled.Warning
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
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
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
    val accent: Color,
    val adaptiveInkAccent: Boolean = false,
)

fun platformMetaFor(platformOrUrl: String): PlatformMeta? {
    val lower = platformOrUrl.lowercase()
    return when {
        lower.contains("bilibili") || lower.contains("b23.tv") ->
            PlatformMeta("B站", Color(0xFF00A1D6))
        lower.contains("youtube") || lower.contains("youtu.be") ->
            PlatformMeta("YouTube", Color(0xFFE03131))
        lower.contains("douyin") ->
            PlatformMeta("抖音", Color(0xFF1E1B18), adaptiveInkAccent = true)
        lower.contains("xiaohongshu") || lower.contains("xhslink") ->
            PlatformMeta("小红书", Color(0xFFE8344E))
        lower.contains("twitter") || lower.contains("x.com") || lower == "x" ->
            PlatformMeta("X", Color(0xFF1E1B18), adaptiveInkAccent = true)
        lower.contains("instagram") || lower.contains("instagr.am") ->
            PlatformMeta("Instagram", Color(0xFFD6336C))
        lower.contains("threads.net") || lower.contains("threads.com") || lower == "threads" ->
            PlatformMeta("Threads", Color(0xFF1E1B18), adaptiveInkAccent = true)
        lower.contains("weibo") ->
            PlatformMeta("微博", Color(0xFFD93829))
        lower.contains("tiktok") ->
            PlatformMeta("TikTok", Color(0xFF1E1B18), adaptiveInkAccent = true)
        lower.contains("kuaishou") || lower.contains("gifshow") || lower.contains("chenzhongtech") ->
            PlatformMeta("快手", Color(0xFFEA580C))
        lower.contains("pinterest") || lower.contains("pin.it") ->
            PlatformMeta("Pinterest", Color(0xFFC92A2A))
        lower.contains("reddit") || lower.contains("redd.it") ->
            PlatformMeta("Reddit", Color(0xFFE8590C))
        lower.contains("zhihu") ->
            PlatformMeta("知乎", Color(0xFF1971C2))
        lower == "direct" ->
            PlatformMeta("直链媒体", Color(0xFF2D7A50))
        else -> null
    }
}

@Composable
fun PlatformDot(meta: PlatformMeta, size: Dp = 8.dp) {
    val c = SdTheme.colors
    val dotColor = if (meta.adaptiveInkAccent) c.foreground else meta.accent
    Box(
        modifier = Modifier
            .size(size)
            .clip(CircleShape)
            .background(dotColor),
    )
}

@Composable
fun BrandLogoMark(size: Dp = 28.dp) {
    Image(
        painter = painterResource(id = R.mipmap.ic_launcher),
        contentDescription = "SuperDownloader",
        modifier = Modifier
            .size(size)
            .clip(RoundedCornerShape(8.dp)),
        contentScale = ContentScale.Crop,
    )
}

/**
 * Restrained warm-paper tonal badge with a single 6.5dp brand color dot.
 */
@Composable
fun PlatformPill(meta: PlatformMeta) {
    val c = SdTheme.colors
    Surface(
        color = c.muted,
        shape = RoundedCornerShape(999.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.5.dp),
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
        ) {
            PlatformDot(meta = meta, size = 6.5.dp)
            Text(
                text = meta.label,
                color = c.foreground,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
            )
        }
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
            modifier = Modifier.padding(horizontal = 8.5.dp, vertical = 3.5.dp),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * Clean single-elevation warm-paper editorial card surface.
 */
@Composable
fun SdSurfaceCard(
    modifier: Modifier = Modifier,
    radius: Dp = 16.dp,
    elevated: Boolean = false,
    content: @Composable () -> Unit,
) {
    val c = SdTheme.colors
    val dark = isSystemInDarkTheme()
    Surface(
        color = c.card,
        shape = RoundedCornerShape(radius),
        border = if (dark || !elevated) BorderStroke(0.6.dp, c.hairline) else null,
        shadowElevation = if (!dark && elevated) 3.dp else 0.dp,
        modifier = modifier,
        content = content,
    )
}

/**
 * Refined warm-paper URL input card with calm detected-platform indicator and terracotta CTA.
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
    val focusManager = LocalFocusManager.current
    val keyboardController = LocalSoftwareKeyboardController.current
    val detected = remember(value) { platformMetaFor(value) }

    fun dismissKeyboard() {
        focusManager.clearFocus()
        keyboardController?.hide()
    }

    SdSurfaceCard(
        radius = 18.dp,
        elevated = true,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 12.dp, top = 12.dp, bottom = 10.dp),
            ) {
                Box(
                    contentAlignment = Alignment.CenterStart,
                    modifier = Modifier
                        .weight(1f)
                        .heightIn(min = 40.dp),
                ) {
                    if (value.isEmpty()) {
                        Text(
                            text = "粘贴链接或分享口令…",
                            style = MaterialTheme.typography.bodyMedium,
                            color = c.mutedForeground.copy(alpha = 0.75f),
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
                                dismissKeyboard()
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
                        modifier = Modifier.size(34.dp),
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
                    color = if (value.isNotBlank() && !isParsing) c.primary else c.muted,
                    shape = CircleShape,
                    modifier = Modifier
                        .size(38.dp)
                        .clip(CircleShape)
                        .clickable(enabled = value.isNotBlank() && !isParsing) {
                            dismissKeyboard()
                            onSubmit()
                        },
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        if (isParsing) {
                            CircularProgressIndicator(
                                color = c.primary,
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(17.dp),
                            )
                        } else {
                            Icon(
                                imageVector = Icons.AutoMirrored.Filled.ArrowForward,
                                contentDescription = "解析",
                                tint = if (value.isNotBlank()) c.primaryForeground else c.mutedForeground,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                }
            }

            HorizontalDivider(
                thickness = 0.5.dp,
                color = c.hairline,
                modifier = Modifier.padding(horizontal = 14.dp),
            )

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 14.dp, vertical = 9.dp),
            ) {
                Box(modifier = Modifier.weight(1f)) {
                    if (detected != null) {
                        PlatformPill(detected)
                    } else {
                        Text(
                            text = "自动识别 13+ 平台与媒体直链",
                            style = MaterialTheme.typography.bodySmall,
                            color = c.mutedForeground,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }

                Spacer(modifier = Modifier.width(8.dp))

                Surface(
                    color = c.primarySoft,
                    shape = RoundedCornerShape(999.dp),
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .clickable(enabled = !isParsing) {
                            dismissKeyboard()
                            onPasteClick()
                        },
                ) {
                    Text(
                        text = "粘贴并解析",
                        style = MaterialTheme.typography.labelMedium,
                        color = c.primary,
                        fontWeight = FontWeight.Medium,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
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
            .clip(RoundedCornerShape(12.dp))
            .background(c.muted),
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
            if (isVideo) {
                Icon(
                    imageVector = Icons.Default.PlayArrow,
                    contentDescription = null,
                    tint = c.mutedForeground.copy(alpha = 0.6f),
                    modifier = Modifier.size(26.dp),
                )
            } else {
                PhotoPlaceholderGlyph(
                    tint = c.mutedForeground.copy(alpha = 0.6f),
                    modifier = Modifier.size(22.dp),
                )
            }
        }

        if (isVideo && bitmap != null) {
            Box(
                modifier = Modifier
                    .size(28.dp)
                    .clip(CircleShape)
                    .background(Color.Black.copy(alpha = 0.48f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Default.PlayArrow,
                    contentDescription = null,
                    tint = Color.White,
                    modifier = Modifier.size(16.dp),
                )
            }
        }

        if (itemCount > 1) {
            Surface(
                color = Color.Black.copy(alpha = 0.62f),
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
                    modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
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
                    lower.contains("hdslb.com") || lower.contains("bilivideo") ->
                        nextConn.setRequestProperty("Referer", "https://www.bilibili.com/")
                    lower.contains("douyinpic") || lower.contains("byteimg") ->
                        nextConn.setRequestProperty("Referer", "https://www.douyin.com/")
                    lower.contains("cdninstagram") || lower.contains("fbcdn") ->
                        nextConn.setRequestProperty("Referer", "https://www.instagram.com/")
                    lower.contains("sinaimg") || lower.contains("weibocdn") ->
                        nextConn.setRequestProperty("Referer", "https://m.weibo.cn/")
                    lower.contains("kwimgs") ->
                        nextConn.setRequestProperty("Referer", "https://www.kuaishou.com/")
                    lower.contains("tiktokcdn") ->
                        nextConn.setRequestProperty("Referer", "https://www.tiktok.com/")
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
 * Refined Media Preview Card: clean single elevation, hairline stream rows (zero nested boxes).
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
        label = collection.platform.uppercase(),
        accent = c.mutedForeground,
    )
    val isMulti = collection.items.size > 1
    val totalStreams = collection.items.sumOf { it.streams.size }

    SdSurfaceCard(
        radius = 16.dp,
        elevated = true,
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
                    modifier = Modifier.size(width = 104.dp, height = 78.dp),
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
                        style = MaterialTheme.typography.titleSmall,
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
                shape = RoundedCornerShape(12.dp),
                contentPadding = PaddingValues(vertical = 13.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 46.dp),
            ) {
                Text(
                    text = if (isMulti) {
                        "下载全部 (${collection.items.size} 项)"
                    } else if (firstItem?.kind == FfiMediaKind.VIDEO) {
                        "下载最高画质"
                    } else if (firstItem?.kind == FfiMediaKind.AUDIO) {
                        "保存音频"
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
                        horizontalArrangement = Arrangement.SpaceBetween,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .clickable { expanded = !expanded }
                            .padding(vertical = 6.dp, horizontal = 2.dp),
                    ) {
                        Text(
                            text = if (isMulti) "选择单项媒体 (${collection.items.size})" else "更多画质选项 ($totalStreams)",
                            style = MaterialTheme.typography.labelMedium,
                            color = c.mutedForeground,
                        )
                        Icon(
                            imageVector = if (expanded) Icons.Default.KeyboardArrowUp else Icons.Default.KeyboardArrowDown,
                            contentDescription = null,
                            tint = c.mutedForeground,
                            modifier = Modifier.size(18.dp),
                        )
                    }

                    AnimatedVisibility(visible = expanded) {
                        Column(modifier = Modifier.padding(top = 2.dp)) {
                            collection.items.forEach { item ->
                                item.streams.forEach { stream ->
                                    val kindLabel = when (item.kind) {
                                        FfiMediaKind.VIDEO -> "视频"
                                        FfiMediaKind.IMAGE -> "图片"
                                        FfiMediaKind.LIVE_PHOTO -> "实况图"
                                        FfiMediaKind.AUDIO -> "音频"
                                    }
                                    HorizontalDivider(thickness = 0.5.dp, color = c.hairline)
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clickable {
                                                val id = repository.downloadItem(item, stream, collection)
                                                onTasksStarted(listOf(id))
                                            }
                                            .padding(vertical = 11.dp, horizontal = 2.dp),
                                    ) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(
                                                text = if (isMulti) {
                                                    "$kindLabel #${item.index}"
                                                } else {
                                                    stream.label?.takeIf { it.isNotBlank() } ?: kindLabel
                                                },
                                                style = MaterialTheme.typography.bodyMedium,
                                                color = c.foreground,
                                                fontWeight = FontWeight.Medium,
                                            )
                                            Text(
                                                text = streamSummary(stream),
                                                style = MaterialTheme.typography.bodySmall,
                                                color = c.mutedForeground,
                                            )
                                        }
                                        Text(
                                            text = "下载",
                                            style = MaterialTheme.typography.labelMedium,
                                            fontWeight = FontWeight.SemiBold,
                                            color = c.primary,
                                        )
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
    SdSurfaceCard(
        radius = 14.dp,
        elevated = false,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 15.dp, vertical = 13.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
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
                    is TaskUiState.Failed -> Icon(
                        imageVector = Icons.Default.Warning,
                        contentDescription = null,
                        tint = c.destructive,
                        modifier = Modifier.size(20.dp),
                    )
                    else -> Box(
                        modifier = Modifier
                            .size(10.dp)
                            .clip(CircleShape)
                            .background(c.mutedForeground),
                    )
                }

                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = task.title,
                        style = MaterialTheme.typography.bodyMedium,
                        fontWeight = FontWeight.Medium,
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
                        Text(
                            text = badgeLabel,
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.SemiBold,
                            color = c.primary,
                        )
                        IconButton(onClick = onCancel, modifier = Modifier.size(34.dp)) {
                            Icon(
                                imageVector = Icons.Default.Clear,
                                contentDescription = "取消",
                                tint = c.mutedForeground,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                    TaskUiState.Saving -> StatusPill("入相册…", c.warningSoft, c.warning)
                    TaskUiState.Completed -> Text(
                        text = "已保存",
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.Medium,
                        color = c.success,
                    )
                    TaskUiState.Cancelled -> Text(
                        text = "已取消",
                        style = MaterialTheme.typography.labelMedium,
                        color = c.mutedForeground,
                    )
                    is TaskUiState.Failed -> Text(
                        text = "失败",
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.Medium,
                        color = c.destructive,
                    )
                }
            }

            if (task.state is TaskUiState.Downloading) {
                val barModifier = Modifier
                    .fillMaxWidth()
                    .height(3.5.dp)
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
