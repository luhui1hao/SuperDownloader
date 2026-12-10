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
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import com.luhui.superdownloader.ui.MediaCollectionCard
import com.luhui.superdownloader.ui.PlatformDot
import com.luhui.superdownloader.ui.PlatformPill
import com.luhui.superdownloader.ui.SdSurfaceCard
import com.luhui.superdownloader.ui.SdTheme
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
    BILIBILI(
        displayName = "哔哩哔哩 (B站)",
        shortName = "B站",
        loginUrl = "https://passport.bilibili.com/login",
        platformKey = "bilibili",
        prefersDesktopWeb = true,
        authOrigins = listOf("https://www.bilibili.com/", "https://api.bilibili.com/"),
        cookieDomains = listOf("bilibili.com", "b23.tv"),
    ),
    YOUTUBE(
        displayName = "YouTube",
        shortName = "YouTube",
        loginUrl = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https://www.youtube.com/",
        platformKey = "youtube",
        prefersDesktopWeb = false,
        authOrigins = listOf("https://www.youtube.com/", "https://accounts.google.com/"),
        cookieDomains = listOf("youtube.com", "google.com", "googleusercontent.com"),
    ),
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
    THREADS(
        displayName = "Threads",
        shortName = "Threads",
        loginUrl = "https://www.threads.net/login",
        platformKey = "threads",
        prefersDesktopWeb = false,
        authOrigins = listOf("https://www.threads.net/", "https://www.threads.com/"),
        cookieDomains = listOf("threads.net", "threads.com"),
    ),
    WEIBO(
        displayName = "微博",
        shortName = "微博",
        loginUrl = "https://passport.weibo.cn/signin/login",
        platformKey = "weibo",
        prefersDesktopWeb = false,
        authOrigins = listOf("https://m.weibo.cn/", "https://weibo.com/", "https://weibo.cn/"),
        cookieDomains = listOf("weibo.cn", "weibo.com", "sina.com.cn"),
    ),
    TIKTOK(
        displayName = "TikTok",
        shortName = "TikTok",
        loginUrl = "https://www.tiktok.com/login",
        platformKey = "tiktok",
        prefersDesktopWeb = false,
        authOrigins = listOf("https://www.tiktok.com/"),
        cookieDomains = listOf("tiktok.com"),
    ),
    KUAISHOU(
        displayName = "快手",
        shortName = "快手",
        loginUrl = "https://www.kuaishou.com/",
        platformKey = "kuaishou",
        prefersDesktopWeb = true,
        authOrigins = listOf("https://www.kuaishou.com/"),
        cookieDomains = listOf("kuaishou.com", "gifshow.com", "chenzhongtech.com"),
    ),
    PINTEREST(
        displayName = "Pinterest",
        shortName = "Pinterest",
        loginUrl = "https://www.pinterest.com/login/",
        platformKey = "pinterest",
        prefersDesktopWeb = false,
        authOrigins = listOf("https://www.pinterest.com/"),
        cookieDomains = listOf("pinterest.com", "pin.it"),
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
            BILIBILI -> name == "SESSDATA"
            YOUTUBE -> name == "SAPISID" || name == "__Secure-1PSID" || name == "__Secure-3PSID" || name == "SID"
            DOUYIN -> name == "sessionid" || name == "sessionid_ss"
            XIAOHONGSHU -> name == "web_session" && !value.startsWith("0300")
            X -> name == "auth_token"
            INSTAGRAM, THREADS -> name == "sessionid"
            WEIBO -> name == "SUB"
            TIKTOK -> name == "sessionid" || name == "sessionid_ss" || name == "sid_tt"
            KUAISHOU -> name == "kuaishou.server.web_st" || name == "passToken" || name == "userId"
            PINTEREST -> name == "_auth" && value == "1"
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
                combined.contains("bilibili") || combined.contains("b23.tv") || combined.contains("b站") || combined.contains("哔哩哔哩") -> BILIBILI
                combined.contains("youtube") || combined.contains("youtu.be") -> YOUTUBE
                combined.contains("douyin") || combined.contains("抖音") -> DOUYIN
                combined.contains("xiaohongshu") || combined.contains("xhslink") || combined.contains("小红书") -> XIAOHONGSHU
                combined.contains("x.com") || combined.contains("twitter.com") || combined.contains("登录 x") -> X
                combined.contains("threads.net") || combined.contains("threads.com") || combined.contains("threads") -> THREADS
                combined.contains("weibo") || combined.contains("微博") -> WEIBO
                combined.contains("tiktok") -> TIKTOK
                combined.contains("kuaishou") || combined.contains("gifshow") || combined.contains("chenzhongtech") || combined.contains("快手") -> KUAISHOU
                combined.contains("pinterest") || combined.contains("pin.it") -> PINTEREST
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
    val focusManager = LocalFocusManager.current
    val keyboardController = LocalSoftwareKeyboardController.current
    var selectedTab by remember { mutableIntStateOf(0) }
    var showAccountsPage by remember { mutableStateOf(false) }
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
            showAccountsPage = false
            pendingRetryUrl = externalLoginRequest.second
            loginTarget = externalLoginRequest.first
            onConsumeExternalLogin()
        }
    }

    LaunchedEffect(externalSyncUri) {
        if (!externalSyncUri.isNullOrBlank()) {
            loginTarget = null
            showAccountsPage = false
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

    if (showAccountsPage) {
        BackHandler { showAccountsPage = false }
        PlatformAccountsScreen(
            refreshTick = cookieRefreshTick,
            onBack = { showAccountsPage = false },
            onSessionsMutated = { cookieRefreshTick += 1 },
            onOpenLogin = { site ->
                pendingRetryUrl = null
                loginTarget = site
            },
        )
        return
    }

    Scaffold(
        containerColor = c.background,
        bottomBar = {
            Column {
                HorizontalDivider(thickness = 0.5.dp, color = c.hairline)
                NavigationBar(
                    containerColor = c.background,
                    tonalElevation = 0.dp,
                ) {
                    NavigationBarItem(
                        selected = selectedTab == 0,
                        onClick = {
                            focusManager.clearFocus()
                            keyboardController?.hide()
                            selectedTab = 0
                        },
                        icon = {
                            BadgedBox(
                                badge = {
                                    if (activeDownloadCount > 0) {
                                        Badge(
                                            containerColor = c.primary,
                                            contentColor = c.primaryForeground,
                                        ) {
                                            Text(activeDownloadCount.toString())
                                        }
                                    }
                                },
                            ) {
                                Icon(
                                    imageVector = Icons.Default.Home,
                                    contentDescription = "下载",
                                )
                            }
                        },
                        label = { Text("下载") },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = c.primary,
                            selectedTextColor = c.primary,
                            indicatorColor = c.primarySoft,
                            unselectedIconColor = c.mutedForeground,
                            unselectedTextColor = c.mutedForeground,
                        ),
                    )
                    NavigationBarItem(
                        selected = selectedTab == 1,
                        onClick = {
                            focusManager.clearFocus()
                            keyboardController?.hide()
                            selectedTab = 1
                        },
                        icon = {
                            Icon(
                                imageVector = Icons.Default.Settings,
                                contentDescription = "设置",
                            )
                        },
                        label = { Text("设置") },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = c.primary,
                            selectedTextColor = c.primary,
                            indicatorColor = c.primarySoft,
                            unselectedIconColor = c.mutedForeground,
                            unselectedTextColor = c.mutedForeground,
                        ),
                    )
                }
            }
        },
        modifier = Modifier.imePadding(),
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                ) {
                    focusManager.clearFocus()
                    keyboardController?.hide()
                },
        ) {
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
                    onOpenAccounts = { showAccountsPage = true },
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
    val focusManager = LocalFocusManager.current
    val keyboardController = LocalSoftwareKeyboardController.current
    val dismissOnScroll = remember(focusManager, keyboardController) {
        object : NestedScrollConnection {
            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                if (source == NestedScrollSource.UserInput) {
                    focusManager.clearFocus()
                    keyboardController?.hide()
                }
                return Offset.Zero
            }
        }
    }
    val inputUrl by repository.inputUrl.collectAsState()
    val isParsing by repository.isParsing.collectAsState()
    val error by repository.parseError.collectAsState()
    val collection by repository.parsed.collectAsState()
    val tasks by repository.tasks.collectAsState()

    val activeCount = tasks.count {
        it.state is TaskUiState.Downloading || it.state is TaskUiState.Saving
    }

    LazyColumn(
        contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 16.dp, bottom = 24.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
        modifier = Modifier
            .fillMaxSize()
            .nestedScroll(dismissOnScroll),
    ) {
        item(key = "screen_title") {
            Text(
                text = "SuperDownloader",
                style = MaterialTheme.typography.headlineMedium,
                color = c.foreground,
                modifier = Modifier.padding(horizontal = 2.dp),
            )
        }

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
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(
                        modifier = Modifier.padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            verticalAlignment = Alignment.Top,
                        ) {
                            Icon(
                                imageVector = Icons.Default.Warning,
                                contentDescription = null,
                                tint = c.destructive,
                                modifier = Modifier
                                    .padding(top = 1.dp)
                                    .size(18.dp),
                            )
                            Text(
                                text = error!!,
                                style = MaterialTheme.typography.bodyMedium,
                                color = c.destructive,
                            )
                        }
                        val verifySite = LoginSite.detect(inputUrl, error!!)
                        if (verifySite != null) {
                            Button(
                                onClick = { onOpenVerify(verifySite, inputUrl) },
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = c.primary,
                                    contentColor = c.primaryForeground,
                                ),
                                shape = RoundedCornerShape(10.dp),
                                contentPadding = PaddingValues(vertical = 10.dp, horizontal = 14.dp),
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = 42.dp),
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
                        .padding(horizontal = 4.dp),
                ) {
                    Text(
                        text = "下载任务",
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.SemiBold,
                        color = c.mutedForeground,
                    )
                    Text(
                        text = if (activeCount > 0) "$activeCount 个进行中" else "${tasks.size} 项",
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.Medium,
                        color = if (activeCount > 0) c.primary else c.mutedForeground,
                    )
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
                EditorialEmptyGuide(supportedPlatforms = repository.supportedPlatforms)
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun EditorialEmptyGuide(supportedPlatforms: List<String>) {
    val c = SdTheme.colors
    val displayPlatforms = remember(supportedPlatforms) {
        if (supportedPlatforms.isNotEmpty()) {
            supportedPlatforms
        } else {
            listOf(
                "bilibili", "youtube", "douyin", "xiaohongshu", "twitter",
                "instagram", "threads", "weibo", "tiktok", "kuaishou",
                "pinterest", "reddit", "zhihu", "direct",
            )
        }
    }

    Column(
        verticalArrangement = Arrangement.spacedBy(20.dp),
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 4.dp),
    ) {
        Column(
            verticalArrangement = Arrangement.spacedBy(14.dp),
            modifier = Modifier.padding(horizontal = 4.dp),
        ) {
            GuideStepRow(
                icon = Icons.Default.Share,
                title = "系统分享菜单直下",
                detail = "在其他 App 中点「分享 → SuperDownloader」，半屏解析保存",
            )
            GuideStepRow(
                icon = Icons.Default.Add,
                title = "分享口令一键识别",
                detail = "复制整段口令或链接，点上方「粘贴并解析」自动提取",
            )
        }

        HorizontalDivider(thickness = 0.5.dp, color = c.hairline)

        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(
                text = "支持平台 (${displayPlatforms.size})",
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.SemiBold,
                color = c.mutedForeground,
                modifier = Modifier.padding(horizontal = 4.dp),
            )

            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(7.dp),
                verticalArrangement = Arrangement.spacedBy(7.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                displayPlatforms.forEach { key ->
                    platformMetaFor(key)?.let { PlatformPill(it) }
                }
            }
        }
    }
}

@Composable
private fun GuideStepRow(
    icon: ImageVector,
    title: String,
    detail: String,
) {
    val c = SdTheme.colors
    Row(
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .size(34.dp)
                .clip(CircleShape)
                .background(c.primarySoft),
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = c.primary,
                modifier = Modifier.size(17.dp),
            )
        }
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleSmall,
                color = c.foreground,
            )
            Text(
                text = detail,
                style = MaterialTheme.typography.bodySmall,
                color = c.mutedForeground,
            )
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
    onOpenAccounts: () -> Unit,
) {
    val c = SdTheme.colors
    val context = LocalContext.current
    val focusManager = LocalFocusManager.current
    val keyboardController = LocalSoftwareKeyboardController.current
    val dismissOnScroll = remember(focusManager, keyboardController) {
        object : NestedScrollConnection {
            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                if (source == NestedScrollSource.UserInput) {
                    focusManager.clearFocus()
                    keyboardController?.hide()
                }
                return Offset.Zero
            }
        }
    }
    val proxy by repository.proxy.collectAsState()
    val cnDirectEnabled by repository.cnDirectEnabled.collectAsState()
    val coroutineScope = rememberCoroutineScope()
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

    val loggedInCount = remember(refreshTick) {
        LoginSite.entries.count { it.hasAuthenticatedSession() }
    }

    LazyColumn(
        contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 16.dp, bottom = 28.dp),
        verticalArrangement = Arrangement.spacedBy(22.dp),
        modifier = Modifier
            .fillMaxSize()
            .nestedScroll(dismissOnScroll),
    ) {
        item(key = "settings_title") {
            Text(
                text = "设置",
                style = MaterialTheme.typography.headlineMedium,
                color = c.foreground,
                modifier = Modifier.padding(horizontal = 2.dp),
            )
        }

        item(key = "accounts_and_sync") {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = "账号与同步",
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = c.mutedForeground,
                    modifier = Modifier.padding(horizontal = 6.dp),
                )

                SdSurfaceCard(
                    radius = 16.dp,
                    elevated = false,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onOpenAccounts() }
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                        ) {
                            Box(
                                contentAlignment = Alignment.Center,
                                modifier = Modifier
                                    .size(32.dp)
                                    .clip(CircleShape)
                                    .background(c.primarySoft),
                            ) {
                                Icon(
                                    imageVector = Icons.Default.Person,
                                    contentDescription = null,
                                    tint = c.primary,
                                    modifier = Modifier.size(18.dp),
                                )
                            }

                            Column(
                                modifier = Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                Text(
                                    text = "平台登录态",
                                    style = MaterialTheme.typography.bodyMedium,
                                    fontWeight = FontWeight.Medium,
                                    color = c.foreground,
                                )
                                Text(
                                    text = if (loggedInCount > 0) {
                                        "已登录 $loggedInCount / ${LoginSite.entries.size} 个平台"
                                    } else {
                                        "支持 ${LoginSite.entries.size} 个平台内置浏览器登录"
                                    },
                                    style = MaterialTheme.typography.bodySmall,
                                    color = c.mutedForeground,
                                )
                            }

                            if (loggedInCount > 0) {
                                Box(
                                    modifier = Modifier
                                        .size(7.dp)
                                        .clip(CircleShape)
                                        .background(c.success),
                                )
                            }

                            Icon(
                                imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                                contentDescription = null,
                                tint = c.mutedForeground.copy(alpha = 0.7f),
                                modifier = Modifier.size(18.dp),
                            )
                        }

                        HorizontalDivider(
                            thickness = 0.5.dp,
                            color = c.hairline,
                            modifier = Modifier.padding(start = 60.dp),
                        )

                        Column(
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                            modifier = Modifier.padding(16.dp),
                        ) {
                            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                Text(
                                    text = "扫码同步桌面登录态",
                                    style = MaterialTheme.typography.bodyMedium,
                                    fontWeight = FontWeight.Medium,
                                    color = c.foreground,
                                )
                                Text(
                                    text = "同一 Wi-Fi 下加密同步电脑端已登录会话",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = c.mutedForeground,
                                )
                            }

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
                                    shape = RoundedCornerShape(10.dp),
                                    contentPadding = PaddingValues(vertical = 10.dp, horizontal = 14.dp),
                                    modifier = Modifier
                                        .weight(1f)
                                        .heightIn(min = 42.dp),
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
                                            style = MaterialTheme.typography.bodyMedium,
                                            fontWeight = FontWeight.Medium,
                                        )
                                    }
                                }

                                Surface(
                                    color = c.muted,
                                    shape = RoundedCornerShape(10.dp),
                                    modifier = Modifier
                                        .heightIn(min = 42.dp)
                                        .clip(RoundedCornerShape(10.dp))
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
                                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                                    ) {
                                        Text(
                                            text = "粘贴链接",
                                            style = MaterialTheme.typography.bodyMedium,
                                            fontWeight = FontWeight.Medium,
                                            color = c.foreground,
                                        )
                                    }
                                }
                            }

                            syncNotice?.let { (isSuccess, message) ->
                                Surface(
                                    color = if (isSuccess) c.successSoft else c.destructiveSoft,
                                    shape = RoundedCornerShape(10.dp),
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
        }

        item(key = "network_section") {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = "网络与路由",
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = c.mutedForeground,
                    modifier = Modifier.padding(horizontal = 6.dp),
                )

                SdSurfaceCard(
                    radius = 16.dp,
                    elevated = false,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                        ) {
                            Column(
                                modifier = Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                Text(
                                    text = "国内平台直连",
                                    style = MaterialTheme.typography.bodyMedium,
                                    fontWeight = FontWeight.Medium,
                                    color = c.foreground,
                                )
                                Text(
                                    text = "B站、抖音、小红书、微博、快手自动绕过代理",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = c.mutedForeground,
                                )
                            }
                            Switch(
                                checked = cnDirectEnabled,
                                onCheckedChange = { repository.setCnDirectEnabled(it) },
                                colors = SwitchDefaults.colors(
                                    checkedThumbColor = c.primaryForeground,
                                    checkedTrackColor = c.primary,
                                ),
                            )
                        }

                        HorizontalDivider(
                            thickness = 0.5.dp,
                            color = c.hairline,
                            modifier = Modifier.padding(start = 16.dp),
                        )

                        Column(
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.padding(16.dp),
                        ) {
                            Text(
                                text = "HTTP / SOCKS5 代理地址",
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.Medium,
                                color = c.foreground,
                            )
                            Surface(
                                color = c.muted,
                                shape = RoundedCornerShape(10.dp),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 11.dp),
                                ) {
                                    Box(modifier = Modifier.weight(1f)) {
                                        if (proxy.isEmpty()) {
                                            Text(
                                                text = "留空则直连，如 http://127.0.0.1:7890",
                                                style = MaterialTheme.typography.bodySmall,
                                                color = c.mutedForeground.copy(alpha = 0.75f),
                                            )
                                        }
                                        BasicTextField(
                                            value = proxy,
                                            onValueChange = { repository.setProxy(it) },
                                            singleLine = true,
                                            textStyle = MaterialTheme.typography.bodyMedium.copy(color = c.foreground),
                                            cursorBrush = SolidColor(c.primary),
                                            keyboardOptions = KeyboardOptions(
                                                keyboardType = KeyboardType.Uri,
                                                imeAction = ImeAction.Done,
                                            ),
                                            keyboardActions = KeyboardActions(
                                                onDone = {
                                                    focusManager.clearFocus()
                                                    keyboardController?.hide()
                                                },
                                            ),
                                            modifier = Modifier.fillMaxWidth(),
                                        )
                                    }
                                    if (proxy.isNotEmpty()) {
                                        Icon(
                                            imageVector = Icons.Default.Clear,
                                            contentDescription = "清空",
                                            tint = c.mutedForeground,
                                            modifier = Modifier
                                                .size(18.dp)
                                                .clickable { repository.setProxy("") },
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        item(key = "engine_footer") {
            Text(
                text = "Rust sd-core 本地解析引擎 · 零外部服务器依赖",
                style = MaterialTheme.typography.labelSmall,
                color = c.mutedForeground.copy(alpha = 0.85f),
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth(),
            )
        }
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

@Composable
private fun PlatformAccountsScreen(
    refreshTick: Int,
    onBack: () -> Unit,
    onSessionsMutated: () -> Unit,
    onOpenLogin: (LoginSite) -> Unit,
) {
    val c = SdTheme.colors
    val coroutineScope = rememberCoroutineScope()
    var sitePendingClear by remember { mutableStateOf<LoginSite?>(null) }
    var showClearAllConfirm by remember { mutableStateOf(false) }

    val sessionStates = remember(refreshTick) {
        LoginSite.entries.associateWith { it.hasAuthenticatedSession() }
    }
    val hasAnySession = sessionStates.values.any { it }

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
                .padding(horizontal = 8.dp, vertical = 8.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = onBack) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                        contentDescription = "返回",
                        tint = c.foreground,
                    )
                }
                Text(
                    text = "平台登录态",
                    style = MaterialTheme.typography.titleMedium,
                    color = c.foreground,
                )
            }

            if (hasAnySession) {
                TextButton(onClick = { showClearAllConfirm = true }) {
                    Text(
                        text = "清除全部",
                        style = MaterialTheme.typography.labelMedium,
                        color = c.destructive,
                    )
                }
            }
        }

        LazyColumn(
            contentPadding = PaddingValues(horizontal = 18.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
            modifier = Modifier.fillMaxSize(),
        ) {
            item(key = "accounts_list") {
                SdSurfaceCard(
                    radius = 16.dp,
                    elevated = false,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column {
                        LoginSite.entries.forEachIndexed { index, site ->
                            val hasSession = sessionStates[site] == true
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp),
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                    modifier = Modifier
                                        .weight(1f)
                                        .clickable { onOpenLogin(site) }
                                        .padding(vertical = 15.dp),
                                ) {
                                    platformMetaFor(site.platformKey)?.let { PlatformDot(it, size = 8.dp) }
                                    Text(
                                        text = site.displayName,
                                        style = MaterialTheme.typography.bodyMedium,
                                        fontWeight = FontWeight.Medium,
                                        color = c.foreground,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        modifier = Modifier.weight(1f),
                                    )
                                    if (hasSession) {
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                                        ) {
                                            Box(
                                                modifier = Modifier
                                                    .size(6.dp)
                                                    .clip(CircleShape)
                                                    .background(c.success),
                                            )
                                            Text(
                                                text = "已登录",
                                                style = MaterialTheme.typography.labelMedium,
                                                color = c.success,
                                            )
                                        }
                                    } else {
                                        Text(
                                            text = "登录",
                                            style = MaterialTheme.typography.labelMedium,
                                            color = c.mutedForeground,
                                        )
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
                                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                                        )
                                    }
                                } else {
                                    Icon(
                                        imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                                        contentDescription = null,
                                        tint = c.mutedForeground.copy(alpha = 0.65f),
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }
                            if (index < LoginSite.entries.lastIndex) {
                                HorizontalDivider(
                                    thickness = 0.5.dp,
                                    color = c.hairline,
                                    modifier = Modifier.padding(start = 36.dp),
                                )
                            }
                        }
                    }
                }
            }

            item(key = "accounts_hint") {
                Text(
                    text = "点击任意平台可打开内置浏览器登录或完成人机验证，Cookie 仅保存在本机。",
                    style = MaterialTheme.typography.bodySmall,
                    color = c.mutedForeground,
                    modifier = Modifier.padding(horizontal = 6.dp),
                )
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
            HorizontalDivider(thickness = 0.5.dp, color = c.hairline)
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
