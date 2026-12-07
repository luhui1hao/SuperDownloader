package com.luhui.superdownloader

import android.annotation.SuppressLint
import android.content.ClipboardManager
import android.content.Context
import android.os.Bundle
import android.os.Message
import android.util.Base64
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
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
import androidx.compose.runtime.DisposableEffect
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
import org.json.JSONObject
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
    val supportedPlatforms = listOf("douyin", "xiaohongshu", "twitter", "instagram", "reddit", "zhihu", "direct")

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
        Triple("小红书", "https://www.xiaohongshu.com/login", "xiaohongshu"),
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
                            val hasSession = remember(refreshTick, key) {
                                hasAuthenticatedSession(key)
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

private fun hasAuthenticatedSession(platformKey: String): Boolean {
    val origins = when (platformKey) {
        "douyin" -> listOf("https://www.douyin.com/", "https://www.iesdouyin.com/")
        "xiaohongshu" -> listOf("https://www.xiaohongshu.com/")
        "twitter" -> listOf("https://x.com/", "https://twitter.com/")
        "instagram" -> listOf("https://www.instagram.com/")
        "reddit" -> listOf("https://www.reddit.com/")
        else -> return false
    }
    val cookieManager = CookieManager.getInstance()
    return origins.any { origin ->
        val raw = cookieManager.getCookie(origin) ?: return@any false
        raw.split(';').any { entry ->
            val eqIndex = entry.indexOf('=')
            if (eqIndex <= 0) return@any false
            val name = entry.substring(0, eqIndex).trim()
            val value = entry.substring(eqIndex + 1).trim()
            isAuthenticatedCookie(platformKey, name, value)
        }
    }
}

private fun isAuthenticatedCookie(platformKey: String, name: String, value: String): Boolean {
    if (value.isEmpty()) return false
    return when (platformKey) {
        "douyin" -> name == "sessionid" || name == "sessionid_ss"
        // Xiaohongshu sets a guest `web_session` prefixed with `0300` before login;
        // authenticated sessions use non-guest tokens (e.g. `0400...`).
        "xiaohongshu" -> name == "web_session" && !value.startsWith("0300")
        "twitter" -> name == "auth_token"
        "instagram" -> name == "sessionid"
        "reddit" -> name == "reddit_session" || (name == "token_v2" && isAuthenticatedRedditToken(value))
        else -> false
    }
}

private fun isAuthenticatedRedditToken(token: String): Boolean {
    val parts = token.split('.')
    if (parts.size != 3) return false
    return runCatching {
        val payloadBytes = Base64.decode(
            parts[1],
            Base64.URL_SAFE or Base64.NO_WRAP or Base64.NO_PADDING,
        )
        val json = JSONObject(String(payloadBytes, Charsets.UTF_8))
        val exp = json.optLong("exp", 0L)
        if (exp > 0L && exp <= System.currentTimeMillis() / 1000L) {
            return false
        }
        val sub = json.optString("sub", "").trim().lowercase()
        sub.isNotEmpty() && sub != "loid" && sub != "loggedout"
    }.getOrDefault(false)
}

private fun detectLoginSite(input: String, error: String): Pair<String, String>? {
    val combined = "$input $error".lowercase()
    return when {
        combined.contains("douyin") || combined.contains("抖音") -> "抖音" to "https://www.douyin.com/"
        combined.contains("xiaohongshu") || combined.contains("xhslink") || combined.contains("小红书") ->
            "小红书" to "https://www.xiaohongshu.com/login"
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
    val isDesktopWeb = url.contains("www.douyin.com") || url.contains("www.xiaohongshu.com")
    val popupStack = remember { mutableListOf<WebView>() }
    var containerRef by remember { mutableStateOf<FrameLayout?>(null) }
    var primaryWebViewRef by remember { mutableStateOf<WebView?>(null) }
    var hasPopup by remember { mutableStateOf(false) }

    fun closePopup(popup: WebView) {
        popupStack.remove(popup)
        containerRef?.removeView(popup)
        popup.stopLoading()
        popup.destroy()
        hasPopup = popupStack.isNotEmpty()
        CookieManager.getInstance().flush()
    }

    fun closeTopPopup() {
        val top = popupStack.lastOrNull() ?: return
        closePopup(top)
    }

    fun handleBackAction() {
        if (popupStack.isNotEmpty()) {
            closeTopPopup()
        } else {
            CookieManager.getInstance().flush()
            onDone()
        }
    }

    BackHandler {
        handleBackAction()
    }

    DisposableEffect(Unit) {
        onDispose {
            popupStack.toList().forEach { popup ->
                containerRef?.removeView(popup)
                popup.stopLoading()
                popup.destroy()
            }
            popupStack.clear()
            primaryWebViewRef?.let { primary ->
                primary.stopLoading()
                primary.destroy()
            }
            primaryWebViewRef = null
            containerRef = null
        }
    }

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
                IconButton(onClick = { handleBackAction() }) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                        contentDescription = if (hasPopup) "关闭弹窗" else "返回",
                        tint = c.foreground,
                    )
                }
                Text(
                    text = if (hasPopup) "$title · 第三方授权登录" else "$title · 登录与验证",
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
                val allowedSchemes = setOf("http", "https", "about", "blob", "data", "javascript")
                val container = FrameLayout(context)
                containerRef = container

                val loginWebViewClient = object : WebViewClient() {
                    override fun shouldOverrideUrlLoading(
                        view: WebView?,
                        request: WebResourceRequest?,
                    ): Boolean {
                        val scheme = request?.url?.scheme?.lowercase() ?: return false
                        return scheme !in allowedSchemes
                    }
                }

                lateinit var attachLoginConfig: (WebView) -> Unit
                val loginWebChromeClient = object : WebChromeClient() {
                    override fun onCreateWindow(
                        view: WebView?,
                        isDialog: Boolean,
                        isUserGesture: Boolean,
                        resultMsg: Message?,
                    ): Boolean {
                        val transport = resultMsg?.obj as? WebView.WebViewTransport ?: return false
                        val popup = WebView(context).apply {
                            layoutParams = FrameLayout.LayoutParams(
                                ViewGroup.LayoutParams.MATCH_PARENT,
                                ViewGroup.LayoutParams.MATCH_PARENT,
                            )
                        }
                        attachLoginConfig(popup)
                        container.addView(popup)
                        popupStack.add(popup)
                        hasPopup = true
                        transport.webView = popup
                        resultMsg.sendToTarget()
                        return true
                    }

                    override fun onCloseWindow(window: WebView?) {
                        if (window != null && popupStack.contains(window)) {
                            closePopup(window)
                        }
                    }
                }

                attachLoginConfig = { webView ->
                    webView.settings.javaScriptEnabled = true
                    webView.settings.domStorageEnabled = true
                    webView.settings.useWideViewPort = true
                    webView.settings.loadWithOverviewMode = true
                    webView.settings.javaScriptCanOpenWindowsAutomatically = true
                    webView.settings.setSupportMultipleWindows(true)
                    if (isDesktopWeb) {
                        webView.settings.userAgentString =
                            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
                    } else {
                        // Strip both `; wv` and `Version/4.0 ` WebView markers so OAuth popups
                        // (e.g. Google Sign-In on X) do not reject with 403 disallowed_useragent.
                        webView.settings.userAgentString = webView.settings.userAgentString
                            .replace(Regex(";\\s*wv\\b"), "")
                            .replace(Regex("\\bVersion/\\d+\\.\\d+\\s*"), "")
                    }
                    CookieManager.getInstance().setAcceptCookie(true)
                    CookieManager.getInstance().setAcceptThirdPartyCookies(webView, true)
                    webView.webViewClient = loginWebViewClient
                    webView.webChromeClient = loginWebChromeClient
                }

                val primary = WebView(context).apply {
                    layoutParams = FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT,
                    )
                }
                attachLoginConfig(primary)
                container.addView(primary)
                primaryWebViewRef = primary
                primary.loadUrl(url)
                container
            },
        )
    }
}
