package com.luhui.superdownloader

import android.Manifest
import android.annotation.SuppressLint
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.os.Build
import android.os.Bundle
import android.os.Message
import android.util.Base64
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.AlertDialog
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
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import com.luhui.superdownloader.ui.BrandLogoMark
import com.luhui.superdownloader.ui.MediaCollectionCard
import com.luhui.superdownloader.ui.PlatformPill
import com.luhui.superdownloader.ui.SdTheme
import com.luhui.superdownloader.ui.StatusPill
import com.luhui.superdownloader.ui.SuperDownloaderTheme
import com.luhui.superdownloader.ui.TaskRowCard
import com.luhui.superdownloader.ui.UrlPillInputBar
import com.luhui.superdownloader.ui.platformMetaFor
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONObject

enum class LoginSite(
    val displayName: String,
    val shortName: String,
    val loginUrl: String,
    val platformKey: String,
    val prefersDesktopWeb: Boolean,
    val authOrigins: List<String>,
    val cookieDomains: List<String>,
) {
    DOUYIN(
        displayName = "抖音",
        shortName = "抖音",
        loginUrl = "https://www.douyin.com/",
        platformKey = "douyin",
        prefersDesktopWeb = true,
        authOrigins = listOf("https://www.douyin.com/", "https://www.iesdouyin.com/"),
        cookieDomains = listOf("douyin.com", "iesdouyin.com", "bytedance.com"),
    ),
    XIAOHONGSHU(
        displayName = "小红书",
        shortName = "小红书",
        loginUrl = "https://www.xiaohongshu.com/login",
        platformKey = "xiaohongshu",
        prefersDesktopWeb = true,
        authOrigins = listOf("https://www.xiaohongshu.com/"),
        cookieDomains = listOf("xiaohongshu.com", "xhscdn.com"),
    ),
    X(
        displayName = "X (Twitter)",
        shortName = "X",
        loginUrl = "https://x.com/i/flow/login",
        platformKey = "twitter",
        prefersDesktopWeb = false,
        authOrigins = listOf("https://x.com/", "https://twitter.com/"),
        cookieDomains = listOf("x.com", "twitter.com"),
    ),
    INSTAGRAM(
        displayName = "Instagram",
        shortName = "Instagram",
        loginUrl = "https://www.instagram.com/accounts/login/",
        platformKey = "instagram",
        prefersDesktopWeb = false,
        authOrigins = listOf("https://www.instagram.com/"),
        cookieDomains = listOf("instagram.com"),
    ),
    REDDIT(
        displayName = "Reddit",
        shortName = "Reddit",
        loginUrl = "https://www.reddit.com/login/",
        platformKey = "reddit",
        prefersDesktopWeb = false,
        authOrigins = listOf("https://www.reddit.com/"),
        cookieDomains = listOf("reddit.com"),
    );

    fun isAuthenticatedCookie(name: String, value: String): Boolean {
        if (value.isEmpty()) return false
        return when (this) {
            DOUYIN -> name == "sessionid" || name == "sessionid_ss"
            // Xiaohongshu sets a guest `web_session` prefixed with `0300` before login;
            // authenticated sessions use non-guest tokens (e.g. `0400...`).
            XIAOHONGSHU -> name == "web_session" && !value.startsWith("0300")
            X -> name == "auth_token"
            INSTAGRAM -> name == "sessionid"
            REDDIT -> name == "reddit_session" || (name == "token_v2" && isAuthenticatedRedditToken(value))
        }
    }

    fun hasAuthenticatedSession(): Boolean = runCatching {
        val cookieManager = CookieManager.getInstance()
        authOrigins.any { origin ->
            val raw = cookieManager.getCookie(origin) ?: return@any false
            raw.split(';').any { entry ->
                val eqIndex = entry.indexOf('=')
                if (eqIndex <= 0) return@any false
                val name = entry.substring(0, eqIndex).trim()
                val value = entry.substring(eqIndex + 1).trim()
                isAuthenticatedCookie(name, value)
            }
        }
    }.getOrDefault(false)

    companion object {
        fun fromPlatformKey(key: String?): LoginSite? =
            entries.firstOrNull { it.platformKey.equals(key, ignoreCase = true) }

        fun detect(input: String, error: String): LoginSite? {
            val combined = "$input $error".lowercase()
            return when {
                combined.contains("douyin") || combined.contains("抖音") -> DOUYIN
                combined.contains("xiaohongshu") || combined.contains("xhslink") || combined.contains("小红书") -> XIAOHONGSHU
                combined.contains("x.com") || combined.contains("twitter.com") || combined.contains("登录 x") -> X
                combined.contains("reddit") -> REDDIT
                combined.contains("instagram") || combined.contains("instagr.am") -> INSTAGRAM
                else -> null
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
    }
}

class MainActivity : ComponentActivity() {
    private val pendingLoginRequest = mutableStateOf<Pair<LoginSite, String?>?>(null)
    private val pendingCookieSyncUri = mutableStateOf<String?>(null)

    private val permissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions()
    ) { /* Permissions are optional enhancements; MediaStore / FGS degrade gracefully if denied. */ }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        requestRuntimePermissionsIfNeeded()

        val repository = DownloadRepository.get(this)
        handleIncomingIntent(intent, repository)

        setContent {
            SuperDownloaderTheme {
                MainScreen(
                    repository = repository,
                    externalLoginRequest = pendingLoginRequest.value,
                    onConsumeExternalLogin = { pendingLoginRequest.value = null },
                    externalSyncUri = pendingCookieSyncUri.value,
                    onConsumeExternalSync = { pendingCookieSyncUri.value = null },
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncomingIntent(intent, DownloadRepository.get(this))
    }

    private fun handleIncomingIntent(intent: Intent?, repository: DownloadRepository) {
        if (intent == null) return

        // Handle `superdownloader://cookie-sync?...` and `superdownloader://...?url=...` deep links.
        val data = intent.data
        if (data != null && data.scheme.equals("superdownloader", ignoreCase = true)) {
            if (data.host.equals("cookie-sync", ignoreCase = true)) {
                pendingCookieSyncUri.value = data.toString()
            } else {
                val target = data.getQueryParameter("url")?.trim()
                if (!target.isNullOrEmpty()) {
                    repository.parseUrl(target)
                }
            }
        }

        // Handle verification hand-off from ShareReceiverActivity.
        val loginKey = intent.getStringExtra(EXTRA_LOGIN_SITE_KEY)
        val site = LoginSite.fromPlatformKey(loginKey)
        if (site != null) {
            val retryUrl = intent.getStringExtra(EXTRA_RETRY_URL)?.trim()?.takeIf { it.isNotEmpty() }
            if (retryUrl != null) {
                repository.setInputUrl(retryUrl)
            }
            pendingLoginRequest.value = site to retryUrl
            intent.removeExtra(EXTRA_LOGIN_SITE_KEY)
            intent.removeExtra(EXTRA_RETRY_URL)
        }
    }

    private fun requestRuntimePermissionsIfNeeded() {
        val needed = mutableListOf<String>()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED
            ) {
                needed += Manifest.permission.POST_NOTIFICATIONS
            }
        }
        if (Build.VERSION.SDK_INT <= Build.VERSION_CODES.P) {
            if (ContextCompat.checkSelfPermission(this, Manifest.permission.WRITE_EXTERNAL_STORAGE)
                != PackageManager.PERMISSION_GRANTED
            ) {
                needed += Manifest.permission.WRITE_EXTERNAL_STORAGE
            }
        }
        if (needed.isNotEmpty()) {
            permissionLauncher.launch(needed.toTypedArray())
        }
    }

    companion object {
        const val EXTRA_LOGIN_SITE_KEY = "extra_login_site_key"
        const val EXTRA_RETRY_URL = "extra_retry_url"
    }
}

@Composable
private fun MainScreen(
    repository: DownloadRepository,
    externalLoginRequest: Pair<LoginSite, String?>?,
    onConsumeExternalLogin: () -> Unit,
    externalSyncUri: String?,
    onConsumeExternalSync: () -> Unit,
) {
    val c = SdTheme.colors
    var selectedTab by remember { mutableIntStateOf(0) }
    var loginTarget by remember { mutableStateOf<LoginSite?>(null) }
    var pendingRetryUrl by remember { mutableStateOf<String?>(null) }
    var cookieRefreshTick by remember { mutableIntStateOf(0) }
    var activeSyncUriForSettings by remember { mutableStateOf<String?>(null) }
    val tasks by repository.tasks.collectAsState()
    val activeDownloadCount = tasks.count {
        it.state is TaskUiState.Downloading || it.state is TaskUiState.Saving
    }

    LaunchedEffect(externalLoginRequest) {
        if (externalLoginRequest != null) {
            selectedTab = 0
            pendingRetryUrl = externalLoginRequest.second
            loginTarget = externalLoginRequest.first
            onConsumeExternalLogin()
        }
    }

    LaunchedEffect(externalSyncUri) {
        if (!externalSyncUri.isNullOrBlank()) {
            loginTarget = null
            selectedTab = 1
            activeSyncUriForSettings = externalSyncUri
            onConsumeExternalSync()
        }
    }

    if (loginTarget != null) {
        val site = loginTarget!!
        WebLoginScreen(
            site = site,
            onDone = {
                loginTarget = null
                cookieRefreshTick += 1
                pendingRetryUrl?.let { retryUrl ->
                    pendingRetryUrl = null
                    if (retryUrl.isNotBlank()) {
                        repository.parseUrl(retryUrl)
                    }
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
            .navigationBarsPadding()
            .imePadding(),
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
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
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
                        showBadgeDot = activeDownloadCount > 0,
                        onClick = { selectedTab = 0 },
                    )
                    HeaderSegmentChip(
                        label = "设置",
                        selected = selectedTab == 1,
                        showBadgeDot = false,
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
                    onOpenVerify = { site, retryUrl ->
                        pendingRetryUrl = retryUrl
                        loginTarget = site
                    },
                )
            } else {
                SettingsWorkspace(
                    repository = repository,
                    refreshTick = cookieRefreshTick,
                    incomingSyncUri = activeSyncUriForSettings,
                    onConsumeIncomingSyncUri = { activeSyncUriForSettings = null },
                    onSessionsMutated = { cookieRefreshTick += 1 },
                    onOpenLogin = { site ->
                        pendingRetryUrl = null
                        loginTarget = site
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
    showBadgeDot: Boolean,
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
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                color = if (selected) c.foreground else c.mutedForeground,
            )
            if (showBadgeDot) {
                Box(
                    modifier = Modifier
                        .size(6.dp)
                        .clip(CircleShape)
                        .background(c.primary),
                )
            }
        }
    }
}

@Composable
private fun DownloadsWorkspace(
    repository: DownloadRepository,
    onOpenVerify: (site: LoginSite, retryUrl: String) -> Unit,
) {
    val c = SdTheme.colors
    val context = LocalContext.current
    val inputUrl by repository.inputUrl.collectAsState()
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
                onValueChange = { repository.setInputUrl(it) },
                isParsing = isParsing,
                onPasteClick = {
                    val clip = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                    val text = clip?.primaryClip?.getItemAt(0)?.coerceToText(context)?.toString()?.trim()
                    if (!text.isNullOrBlank()) {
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
                        val verifySite = LoginSite.detect(inputUrl, error!!)
                        if (verifySite != null) {
                            Button(
                                onClick = { onOpenVerify(verifySite, inputUrl) },
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = c.primary,
                                    contentColor = c.primaryForeground,
                                ),
                                shape = RoundedCornerShape(12.dp),
                                contentPadding = PaddingValues(vertical = 10.dp, horizontal = 14.dp),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text(
                                    text = "打开内置浏览器完成 ${verifySite.shortName} 验证并重试",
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
    val supportedPlatforms = listOf("douyin", "xiaohongshu", "twitter", "instagram", "reddit", "zhihu")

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
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
            ) {
                supportedPlatforms.forEach { key ->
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
    incomingSyncUri: String?,
    onConsumeIncomingSyncUri: () -> Unit,
    onSessionsMutated: () -> Unit,
    onOpenLogin: (LoginSite) -> Unit,
) {
    val c = SdTheme.colors
    val context = LocalContext.current
    val proxy by repository.proxy.collectAsState()
    val coroutineScope = rememberCoroutineScope()
    var sitePendingClear by remember { mutableStateOf<LoginSite?>(null) }
    var showClearAllConfirm by remember { mutableStateOf(false) }
    var isSyncingDesktop by remember { mutableStateOf(false) }
    var syncNotice by remember { mutableStateOf<Pair<Boolean, String>?>(null) }
    var showPasteSyncDialog by remember { mutableStateOf(false) }
    var manualSyncUriInput by remember { mutableStateOf("") }

    fun runDesktopSync(rawUri: String) {
        if (isSyncingDesktop) return
        coroutineScope.launch {
            isSyncingDesktop = true
            syncNotice = null
            runCatching {
                CookieSyncClient.syncFromDesktop(rawUri)
            }.onSuccess { result ->
                onSessionsMutated()
                val names = result.displayNames.joinToString("、")
                syncNotice = true to "已同步 $names（共 ${result.cookieCount} 条 Cookie）"
            }.onFailure { err ->
                syncNotice = false to (err.message ?: "同步失败，请确认处于同一局域网并重新扫码")
            }
            isSyncingDesktop = false
        }
    }

    val qrScannerLauncher = rememberLauncherForActivityResult(ScanContract()) { result ->
        val contents = result.contents?.trim()
        if (!contents.isNullOrEmpty()) {
            runDesktopSync(contents)
        }
    }

    LaunchedEffect(incomingSyncUri) {
        if (!incomingSyncUri.isNullOrBlank()) {
            val uri = incomingSyncUri
            onConsumeIncomingSyncUri()
            runDesktopSync(uri)
        }
    }

    val sessionStates = remember(refreshTick) {
        LoginSite.entries.associateWith { it.hasAuthenticatedSession() }
    }
    val hasAnySession = sessionStates.values.any { it }

    LazyColumn(
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
        modifier = Modifier.fillMaxSize(),
    ) {
        item(key = "desktop_sync_section") {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = "桌面端一键同步",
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
                        Text(
                            text = "扫码同步桌面登录态",
                            style = MaterialTheme.typography.titleSmall,
                            color = c.foreground,
                        )
                        Text(
                            text = "在电脑端打开「设置 → 网络与登录 → 手机端同步」生成二维码，手机扫码即可通过局域网端到端加密同步全部已登录平台会话，免重复登录。",
                            style = MaterialTheme.typography.bodySmall,
                            color = c.mutedForeground,
                            lineHeight = MaterialTheme.typography.bodyMedium.lineHeight,
                        )

                        Row(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Button(
                                onClick = {
                                    val options = ScanOptions().apply {
                                        setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                                        setPrompt("扫描桌面端 SuperDownloader 同步二维码")
                                        setBeepEnabled(false)
                                        setOrientationLocked(false)
                                    }
                                    qrScannerLauncher.launch(options)
                                },
                                enabled = !isSyncingDesktop,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = c.primary,
                                    contentColor = c.primaryForeground,
                                ),
                                shape = RoundedCornerShape(12.dp),
                                contentPadding = PaddingValues(vertical = 10.dp, horizontal = 14.dp),
                                modifier = Modifier.weight(1f),
                            ) {
                                if (isSyncingDesktop) {
                                    CircularProgressIndicator(
                                        color = c.primaryForeground,
                                        strokeWidth = 2.dp,
                                        modifier = Modifier.size(16.dp),
                                    )
                                } else {
                                    Text(
                                        text = "扫码同步",
                                        style = MaterialTheme.typography.labelMedium,
                                        fontWeight = FontWeight.SemiBold,
                                    )
                                }
                            }

                            Surface(
                                color = c.muted,
                                shape = RoundedCornerShape(12.dp),
                                border = BorderStroke(1.dp, c.border),
                                modifier = Modifier
                                    .clip(RoundedCornerShape(12.dp))
                                    .clickable(enabled = !isSyncingDesktop) {
                                        val clip = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                                        val text = clip?.primaryClip?.getItemAt(0)?.coerceToText(context)?.toString()?.trim()
                                        if (CookieSyncClient.isCookieSyncUri(text)) {
                                            runDesktopSync(text!!)
                                        } else {
                                            manualSyncUriInput = text.orEmpty()
                                            showPasteSyncDialog = true
                                        }
                                    },
                            ) {
                                Box(
                                    contentAlignment = Alignment.Center,
                                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 11.dp),
                                ) {
                                    Text(
                                        text = "粘贴链接",
                                        style = MaterialTheme.typography.labelMedium,
                                        fontWeight = FontWeight.Medium,
                                        color = c.foreground,
                                    )
                                }
                            }
                        }

                        syncNotice?.let { (isSuccess, message) ->
                            Surface(
                                color = if (isSuccess) c.successSoft else c.destructiveSoft,
                                shape = RoundedCornerShape(12.dp),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text(
                                    text = message,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = if (isSuccess) c.success else c.destructive,
                                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
        item(key = "accounts_section") {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 4.dp),
                ) {
                    Text(
                        text = "平台会话与登录",
                        style = MaterialTheme.typography.titleSmall,
                        color = c.mutedForeground,
                    )
                    if (hasAnySession) {
                        Text(
                            text = "清除全部",
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.Medium,
                            color = c.destructive,
                            modifier = Modifier
                                .clip(RoundedCornerShape(6.dp))
                                .clickable { showClearAllConfirm = true }
                                .padding(horizontal = 6.dp, vertical = 2.dp),
                        )
                    }
                }
                Surface(
                    color = c.card,
                    shape = RoundedCornerShape(20.dp),
                    border = BorderStroke(1.dp, c.border),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column {
                        LoginSite.entries.forEachIndexed { index, site ->
                            val hasSession = sessionStates[site] == true
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp),
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    modifier = Modifier
                                        .weight(1f)
                                        .clickable { onOpenLogin(site) }
                                        .padding(vertical = 14.dp),
                                ) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                                    ) {
                                        platformMetaFor(site.platformKey)?.let { PlatformPill(it) }
                                        Text(
                                            text = site.displayName,
                                            style = MaterialTheme.typography.titleSmall,
                                            color = c.foreground,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    if (hasSession) {
                                        StatusPill("已有会话", c.successSoft, c.success)
                                    } else {
                                        StatusPill("登录 / 验证", c.muted, c.mutedForeground)
                                    }
                                }

                                if (hasSession) {
                                    Surface(
                                        color = c.destructiveSoft,
                                        shape = RoundedCornerShape(999.dp),
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(999.dp))
                                            .clickable { sitePendingClear = site },
                                    ) {
                                        Text(
                                            text = "清除",
                                            style = MaterialTheme.typography.labelSmall,
                                            fontWeight = FontWeight.Medium,
                                            color = c.destructive,
                                            modifier = Modifier.padding(horizontal = 9.dp, vertical = 5.dp),
                                        )
                                    }
                                } else {
                                    Icon(
                                        imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                                        contentDescription = null,
                                        tint = c.mutedForeground,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }
                            if (index < LoginSite.entries.lastIndex) {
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

    sitePendingClear?.let { targetSite ->
        AlertDialog(
            onDismissRequest = { sitePendingClear = null },
            title = { Text("清除 ${targetSite.displayName} 的登录态？") },
            text = { Text("将清除该平台的 Cookie 与网页缓存，之后需要重新登录或验证。") },
            confirmButton = {
                TextButton(
                    onClick = {
                        sitePendingClear = null
                        coroutineScope.launch {
                            AndroidPlatformBridge.clearSession(targetSite.cookieDomains)
                            onSessionsMutated()
                        }
                    },
                ) {
                    Text("清除登录态", color = c.destructive, fontWeight = FontWeight.SemiBold)
                }
            },
            dismissButton = {
                TextButton(onClick = { sitePendingClear = null }) {
                    Text("取消", color = c.mutedForeground)
                }
            },
        )
    }

    if (showClearAllConfirm) {
        AlertDialog(
            onDismissRequest = { showClearAllConfirm = false },
            title = { Text("清除全部平台的登录态？") },
            text = { Text("将清空内置浏览器中的所有平台 Cookie 与本地存储数据。") },
            confirmButton = {
                TextButton(
                    onClick = {
                        showClearAllConfirm = false
                        coroutineScope.launch {
                            AndroidPlatformBridge.clearAllSessions()
                            onSessionsMutated()
                        }
                    },
                ) {
                    Text("清除全部", color = c.destructive, fontWeight = FontWeight.SemiBold)
                }
            },
            dismissButton = {
                TextButton(onClick = { showClearAllConfirm = false }) {
                    Text("取消", color = c.mutedForeground)
                }
            },
        )
    }

    if (showPasteSyncDialog) {
        AlertDialog(
            onDismissRequest = { showPasteSyncDialog = false },
            title = { Text("粘贴桌面端同步链接") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = "请粘贴从桌面端复制的 superdownloader://cookie-sync?... 链接：",
                        style = MaterialTheme.typography.bodySmall,
                        color = c.mutedForeground,
                    )
                    Surface(
                        color = c.muted,
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(1.dp, c.border),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Box(modifier = Modifier.padding(horizontal = 10.dp, vertical = 10.dp)) {
                            if (manualSyncUriInput.isEmpty()) {
                                Text(
                                    text = "superdownloader://cookie-sync?...",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = c.mutedForeground,
                                )
                            }
                            BasicTextField(
                                value = manualSyncUriInput,
                                onValueChange = { manualSyncUriInput = it },
                                textStyle = MaterialTheme.typography.bodySmall.copy(color = c.foreground),
                                cursorBrush = SolidColor(c.primary),
                                maxLines = 3,
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val trimmed = manualSyncUriInput.trim()
                        showPasteSyncDialog = false
                        if (trimmed.isNotEmpty()) {
                            runDesktopSync(trimmed)
                        }
                    },
                ) {
                    Text("立即同步", color = c.primary, fontWeight = FontWeight.SemiBold)
                }
            },
            dismissButton = {
                TextButton(onClick = { showPasteSyncDialog = false }) {
                    Text("取消", color = c.mutedForeground)
                }
            },
        )
    }
}

@SuppressLint("SetJavaScriptEnabled")
@Composable
private fun WebLoginScreen(site: LoginSite, onDone: () -> Unit) {
    val c = SdTheme.colors
    val popupStack = remember { mutableListOf<WebView>() }
    var containerRef by remember { mutableStateOf<FrameLayout?>(null) }
    var primaryWebViewRef by remember { mutableStateOf<WebView?>(null) }
    var hasPopup by remember { mutableStateOf(false) }
    var isLoading by remember { mutableStateOf(true) }
    var loginDetected by remember { mutableStateOf(false) }

    fun activeWebView(): WebView? = popupStack.lastOrNull() ?: primaryWebViewRef

    fun checkAuthNow() {
        if (!loginDetected && site.hasAuthenticatedSession()) {
            loginDetected = true
        }
    }

    fun closePopup(popup: WebView) {
        popupStack.remove(popup)
        containerRef?.removeView(popup)
        popup.stopLoading()
        popup.destroy()
        hasPopup = popupStack.isNotEmpty()
        isLoading = false
        CookieManager.getInstance().flush()
        checkAuthNow()
    }

    fun closeTopPopup() {
        val top = popupStack.lastOrNull() ?: return
        closePopup(top)
    }

    fun reloadActive() {
        val active = activeWebView() ?: return
        if (!active.url.isNullOrBlank()) {
            active.reload()
        } else if (active === primaryWebViewRef) {
            active.loadUrl(site.loginUrl)
        }
    }

    fun handleToolbarBack() {
        if (popupStack.isNotEmpty()) {
            closeTopPopup()
        } else {
            CookieManager.getInstance().flush()
            onDone()
        }
    }

    fun handleSystemBack() {
        val active = activeWebView()
        if (active != null && active.canGoBack()) {
            active.goBack()
        } else {
            handleToolbarBack()
        }
    }

    BackHandler {
        handleSystemBack()
    }

    LaunchedEffect(site) {
        while (!loginDetected) {
            delay(2_000L)
            if (site.hasAuthenticatedSession()) {
                loginDetected = true
                break
            }
        }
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
            .navigationBarsPadding()
            .imePadding(),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 10.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.weight(1f),
            ) {
                IconButton(onClick = { handleToolbarBack() }) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                        contentDescription = if (hasPopup) "关闭弹窗" else "返回",
                        tint = c.foreground,
                    )
                }
                Text(
                    text = if (hasPopup) "${site.shortName} · 第三方授权登录" else "${site.shortName} · 登录与验证",
                    style = MaterialTheme.typography.titleMedium,
                    color = c.foreground,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = { reloadActive() }) {
                    Icon(
                        imageVector = Icons.Default.Refresh,
                        contentDescription = "刷新页面",
                        tint = c.mutedForeground,
                        modifier = Modifier.size(20.dp),
                    )
                }
                Button(
                    onClick = {
                        CookieManager.getInstance().flush()
                        onDone()
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = if (loginDetected) c.success else c.primary,
                        contentColor = c.primaryForeground,
                    ),
                    shape = RoundedCornerShape(10.dp),
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp),
                    modifier = Modifier.padding(end = 8.dp),
                ) {
                    Text(
                        text = if (loginDetected) "保存并完成" else "完成",
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }

        AnimatedVisibility(visible = loginDetected) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .background(c.successSoft)
                    .padding(horizontal = 14.dp, vertical = 8.dp),
            ) {
                Icon(
                    imageVector = Icons.Default.CheckCircle,
                    contentDescription = null,
                    tint = c.success,
                    modifier = Modifier.size(16.dp),
                )
                Text(
                    text = "已检测到 ${site.shortName} 登录态，点右上角即可保存返回",
                    style = MaterialTheme.typography.labelMedium,
                    color = c.success,
                )
            }
        }

        Box(modifier = Modifier.fillMaxWidth()) {
            HorizontalDivider(color = c.border)
            if (isLoading) {
                LinearProgressIndicator(
                    color = c.primary,
                    trackColor = c.secondary,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(2.dp),
                )
            }
        }

        AndroidView(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f),
            factory = { context ->
                val container = FrameLayout(context)
                containerRef = container

                val loginWebViewClient = object : WebViewClient() {
                    override fun shouldOverrideUrlLoading(
                        view: WebView?,
                        request: WebResourceRequest?,
                    ): Boolean {
                        val scheme = request?.url?.scheme?.lowercase() ?: return false
                        if (scheme !in AndroidPlatformBridge.ALLOWED_WEB_SCHEMES) {
                            // If a freshly opened OAuth/blank popup immediately tries to launch an
                            // external app scheme, close it so it does not leave a blank overlay.
                            if (view != null && view !== primaryWebViewRef && view.url.isNullOrBlank()) {
                                closePopup(view)
                            }
                            return true
                        }
                        return false
                    }

                    override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
                        super.onPageStarted(view, url, favicon)
                        isLoading = true
                    }

                    override fun onPageFinished(view: WebView?, url: String?) {
                        super.onPageFinished(view, url)
                        isLoading = false
                        CookieManager.getInstance().flush()
                        checkAuthNow()
                    }

                    override fun onReceivedError(
                        view: WebView?,
                        request: WebResourceRequest?,
                        error: WebResourceError?,
                    ) {
                        super.onReceivedError(view, request, error)
                        if (request?.isForMainFrame == true) {
                            isLoading = false
                        }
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
                        isLoading = true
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
                    if (site.prefersDesktopWeb) {
                        webView.settings.userAgentString = AndroidPlatformBridge.DESKTOP_CHROME_UA
                    } else {
                        webView.settings.userAgentString =
                            AndroidPlatformBridge.sanitizeMobileUserAgent(webView.settings.userAgentString)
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
                primary.loadUrl(site.loginUrl)
                container
            },
        )
    }
}
