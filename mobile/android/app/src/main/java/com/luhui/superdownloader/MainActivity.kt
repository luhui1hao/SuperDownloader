package com.luhui.superdownloader

import android.annotation.SuppressLint
import android.content.ClipboardManager
import android.content.Context
import android.os.Bundle
import android.webkit.CookieManager
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import com.luhui.superdownloader.ui.BrandLogoMark
import com.luhui.superdownloader.ui.MediaCollectionCard
import com.luhui.superdownloader.ui.PlatformPill
import com.luhui.superdownloader.ui.SdTheme
import com.luhui.superdownloader.ui.StatusPill
import com.luhui.superdownloader.ui.SuperDownloaderTheme
import com.luhui.superdownloader.ui.TaskRowCard
import com.luhui.superdownloader.ui.UrlPillInputBar
import com.luhui.superdownloader.ui.platformMetaFor

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val repository = DownloadRepository.get(this)
        setContent {
            SuperDownloaderTheme {
                MainScreen(repository = repository)
            }
        }
    }
}

@Composable
private fun MainScreen(repository: DownloadRepository) {
    val c = SdTheme.colors
    var selectedTab by remember { mutableIntStateOf(0) }
    var loginTarget by remember { mutableStateOf<Pair<String, String>?>(null) }
    var pendingRetryUrl by remember { mutableStateOf<String?>(null) }
    var cookieRefreshTick by remember { mutableIntStateOf(0) }

    if (loginTarget != null) {
        val (title, url) = loginTarget!!
        WebLoginScreen(
            title = title,
            url = url,
            onDone = {
                loginTarget = null
                cookieRefreshTick += 1
                pendingRetryUrl?.let { retryUrl ->
                    pendingRetryUrl = null
                    repository.parseUrl(retryUrl)
                }
            },
        )
        return
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.background)
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        // Minimal editorial header with desktop-inspired segmented pill switcher
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 18.dp, vertical = 14.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                BrandLogoMark(size = 30.dp)
                Text(
                    text = "SuperDownloader",
                    style = MaterialTheme.typography.headlineSmall,
                    color = c.foreground,
                )
            }

            Surface(
                color = c.secondary,
                shape = RoundedCornerShape(14.dp),
                border = BorderStroke(1.dp, c.border),
            ) {
                Row(
                    modifier = Modifier.padding(3.dp),
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    HeaderSegmentChip(
                        label = "下载",
                        selected = selectedTab == 0,
                        onClick = { selectedTab = 0 },
                    )
                    HeaderSegmentChip(
                        label = "设置",
                        selected = selectedTab == 1,
                        onClick = { selectedTab = 1 },
                    )
                }
            }
        }

        HorizontalDivider(color = c.border)

        Box(modifier = Modifier.weight(1f)) {
            if (selectedTab == 0) {
                DownloadsWorkspace(
                    repository = repository,
                    onOpenVerify = { siteName, siteUrl, retryUrl ->
                        pendingRetryUrl = retryUrl
                        loginTarget = siteName to siteUrl
                    },
                )
            } else {
                SettingsWorkspace(
                    repository = repository,
                    refreshTick = cookieRefreshTick,
                    onOpenLogin = { siteName, siteUrl ->
                        pendingRetryUrl = null
                        loginTarget = siteName to siteUrl
                    },
                )
            }
        }
    }
}

@Composable
private fun HeaderSegmentChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val c = SdTheme.colors
    Surface(
        color = if (selected) c.card else c.secondary,
        shape = RoundedCornerShape(10.dp),
        shadowElevation = if (selected) 1.dp else 0.dp,
        modifier = Modifier
            .clip(RoundedCornerShape(10.dp))
            .clickable { onClick() },
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
            color = if (selected) c.foreground else c.mutedForeground,
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
        )
    }
}

@Composable
private fun DownloadsWorkspace(
    repository: DownloadRepository,
    onOpenVerify: (siteName: String, siteUrl: String, retryUrl: String) -> Unit,
) {
    val c = SdTheme.colors
    val context = LocalContext.current
    var inputUrl by remember { mutableStateOf("") }
    val isParsing by repository.isParsing.collectAsState()
    val error by repository.parseError.collectAsState()
    val collection by repository.parsed.collectAsState()
    val tasks by repository.tasks.collectAsState()

    val activeCount = tasks.count {
        it.state is TaskUiState.Downloading || it.state is TaskUiState.Saving
    }

    LazyColumn(
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        item(key = "url_bar") {
            UrlPillInputBar(
                value = inputUrl,
                onValueChange = { inputUrl = it },
                isParsing = isParsing,
                onPasteClick = {
                    val clip = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                    val text = clip?.primaryClip?.getItemAt(0)?.coerceToText(context)?.toString()?.trim()
                    if (!text.isNullOrBlank()) {
                        inputUrl = text
                        repository.parseUrl(text)
                    }
                },
                onSubmit = { repository.parseUrl(inputUrl) },
            )
        }

        if (error != null) {
            item(key = "parse_error") {
                Surface(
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
                            text = error!!,
                            style = MaterialTheme.typography.bodyMedium,
                            color = c.destructive,
                        )
                        val verifySite = detectLoginSite(inputUrl, error!!)
                        if (verifySite != null) {
                            Button(
                                onClick = { onOpenVerify(verifySite.first, verifySite.second, inputUrl) },
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = c.primary,
                                    contentColor = c.primaryForeground,
                                ),
                                shape = RoundedCornerShape(12.dp),
                                contentPadding = PaddingValues(vertical = 10.dp, horizontal = 14.dp),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text(
                                    text = "打开内置浏览器完成 ${verifySite.first} 验证并重试",
                                    style = MaterialTheme.typography.labelMedium,
                                    fontWeight = FontWeight.SemiBold,
                                )
                            }
                        }
                    }
                }
            }
        }

        if (collection != null) {
            item(key = "parsed_card") {
                MediaCollectionCard(collection = collection!!, repository = repository)
            }
        }

        if (tasks.isNotEmpty()) {
            item(key = "tasks_header") {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 4.dp),
                ) {
                    Text(
                        text = "下载任务 (${tasks.size})",
                        style = MaterialTheme.typography.titleMedium,
                        color = c.foreground,
                    )
                    if (activeCount > 0) {
                        StatusPill("$activeCount 个进行中", c.primarySoft, c.primary)
                    }
                }
            }

            items(tasks, key = { it.id }) { task ->
                TaskRowCard(
                    task = task,
                    onCancel = { repository.cancelTask(task.id) },
                )
            }
        } else if (collection == null && error == null) {
            item(key = "empty_guide") {
                EmptyGuideCard()
            }
        }
    }
}

@Composable
private fun EmptyGuideCard() {
    val c = SdTheme.colors
    val supportedPlatforms = listOf("douyin", "xiaohongshu", "twitter", "reddit", "zhihu", "direct")

    Surface(
        color = c.card,
        shape = RoundedCornerShape(20.dp),
        border = BorderStroke(1.dp, c.border),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = "两种极速下载方式",
                style = MaterialTheme.typography.titleSmall,
                color = c.foreground,
            )
            Text(
                text = "1. 在抖音、小红书、X 或浏览器中点「分享 → SuperDownloader」，不离开当前 App 即可半屏直下。\n2. 直接复制整段分享口令，点击上方「粘贴并解析」，自动提取链接并保存到系统相册。",
                style = MaterialTheme.typography.bodySmall,
                color = c.mutedForeground,
                lineHeight = MaterialTheme.typography.bodyMedium.lineHeight,
            )

            HorizontalDivider(color = c.border)

            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                supportedPlatforms.take(5).forEach { key ->
                    platformMetaFor(key)?.let { PlatformPill(it) }
                }
            }
        }
    }
}

@Composable
private fun SettingsWorkspace(
    repository: DownloadRepository,
    refreshTick: Int,
    onOpenLogin: (siteName: String, siteUrl: String) -> Unit,
) {
    val c = SdTheme.colors
    val proxy by repository.proxy.collectAsState()
    val sites = listOf(
        Triple("抖音", "https://www.douyin.com/", "douyin"),
        Triple("小红书", "https://www.xiaohongshu.com/", "xiaohongshu"),
        Triple("X (Twitter)", "https://x.com/i/flow/login", "twitter"),
        Triple("Instagram", "https://www.instagram.com/accounts/login/", "instagram"),
        Triple("Reddit", "https://www.reddit.com/login/", "reddit"),
    )

    LazyColumn(
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        item(key = "accounts_section") {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = "平台会话与登录",
                    style = MaterialTheme.typography.titleSmall,
                    color = c.mutedForeground,
                    modifier = Modifier.padding(horizontal = 4.dp),
                )
                Surface(
                    color = c.card,
                    shape = RoundedCornerShape(20.dp),
                    border = BorderStroke(1.dp, c.border),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column {
                        sites.forEachIndexed { index, (name, url, key) ->
                            val hasSession = remember(refreshTick, url) {
                                !CookieManager.getInstance().getCookie(url).isNullOrBlank()
                            }
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { onOpenLogin(name, url) }
                                    .padding(horizontal = 16.dp, vertical = 14.dp),
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    platformMetaFor(key)?.let { PlatformPill(it) }
                                    Text(
                                        text = name,
                                        style = MaterialTheme.typography.titleSmall,
                                        color = c.foreground,
                                    )
                                }
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    if (hasSession) {
                                        StatusPill("已有会话", c.successSoft, c.success)
                                    } else {
                                        StatusPill("登录 / 验证", c.muted, c.mutedForeground)
                                    }
                                    Icon(
                                        imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                                        contentDescription = null,
                                        tint = c.mutedForeground,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }
                            if (index < sites.lastIndex) {
                                HorizontalDivider(
                                    color = c.border,
                                    modifier = Modifier.padding(horizontal = 16.dp),
                                )
                            }
                        }
                    }
                }
            }
        }

        item(key = "proxy_section") {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = "网络代理",
                    style = MaterialTheme.typography.titleSmall,
                    color = c.mutedForeground,
                    modifier = Modifier.padding(horizontal = 4.dp),
                )
                Surface(
                    color = c.card,
                    shape = RoundedCornerShape(20.dp),
                    border = BorderStroke(1.dp, c.border),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Default.Settings,
                                contentDescription = null,
                                tint = c.primary,
                                modifier = Modifier.size(18.dp),
                            )
                            Text(
                                text = "HTTP / SOCKS5 代理地址",
                                style = MaterialTheme.typography.titleSmall,
                                color = c.foreground,
                            )
                        }
                        Surface(
                            color = c.muted,
                            shape = RoundedCornerShape(12.dp),
                            border = BorderStroke(1.dp, c.border),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Box(modifier = Modifier.padding(horizontal = 12.dp, vertical = 12.dp)) {
                                if (proxy.isEmpty()) {
                                    Text(
                                        text = "留空则直连，例如 http://127.0.0.1:7890",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = c.mutedForeground,
                                    )
                                }
                                BasicTextField(
                                    value = proxy,
                                    onValueChange = { repository.setProxy(it) },
                                    singleLine = true,
                                    textStyle = MaterialTheme.typography.bodyMedium.copy(color = c.foreground),
                                    cursorBrush = SolidColor(c.primary),
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                        }
                        Text(
                            text = "核心引擎由 Rust sd-core 驱动 · 100% 本地解析 · 零外部依赖",
                            style = MaterialTheme.typography.labelSmall,
                            color = c.mutedForeground,
                        )
                    }
                }
            }
        }
    }
}

private fun detectLoginSite(input: String, error: String): Pair<String, String>? {
    val combined = "$input $error".lowercase()
    return when {
        combined.contains("douyin") || combined.contains("抖音") -> "抖音" to "https://www.douyin.com/"
        combined.contains("xiaohongshu") || combined.contains("xhslink") || combined.contains("小红书") ->
            "小红书" to "https://www.xiaohongshu.com/"
        combined.contains("x.com") || combined.contains("twitter.com") || combined.contains("登录 x") ->
            "X" to "https://x.com/i/flow/login"
        combined.contains("reddit") -> "Reddit" to "https://www.reddit.com/login/"
        combined.contains("instagram") -> "Instagram" to "https://www.instagram.com/accounts/login/"
        else -> null
    }
}

@SuppressLint("SetJavaScriptEnabled")
@Composable
private fun WebLoginScreen(title: String, url: String, onDone: () -> Unit) {
    val c = SdTheme.colors
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.background)
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 10.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = {
                    CookieManager.getInstance().flush()
                    onDone()
                }) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                        contentDescription = "返回",
                        tint = c.foreground,
                    )
                }
                Text(
                    text = "$title · 登录与验证",
                    style = MaterialTheme.typography.titleMedium,
                    color = c.foreground,
                )
            }
            Button(
                onClick = {
                    CookieManager.getInstance().flush()
                    onDone()
                },
                colors = ButtonDefaults.buttonColors(
                    containerColor = c.primary,
                    contentColor = c.primaryForeground,
                ),
                shape = RoundedCornerShape(10.dp),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp),
                modifier = Modifier.padding(end = 8.dp),
            ) {
                Text("完成", style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.SemiBold)
            }
        }

        HorizontalDivider(color = c.border)

        AndroidView(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f),
            factory = { context ->
                WebView(context).apply {
                    settings.javaScriptEnabled = true
                    settings.domStorageEnabled = true
                    settings.useWideViewPort = true
                    settings.loadWithOverviewMode = true
                    if (url.contains("www.douyin.com")) {
                        settings.userAgentString =
                            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
                    } else {
                        settings.userAgentString = settings.userAgentString.replace("; wv)", ")")
                    }
                    CookieManager.getInstance().setAcceptThirdPartyCookies(this, true)
                    webViewClient = WebViewClient()
                    loadUrl(url)
                }
            },
        )
    }
}
