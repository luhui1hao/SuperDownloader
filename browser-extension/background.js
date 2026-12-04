const NATIVE_HOST = "com.luhui.super_downloader.cookie_host";
const SETTINGS_STORAGE_KEY = "sd_extension_settings";
const COOKIE_STATUS_STORAGE_KEY = "sd_cookie_sync_status";
const TWITTER_DOWNLOADED_STORAGE_KEY = "sd_twitter_downloaded_posts";
const MAX_TWITTER_DOWNLOADED_HISTORY = 5000;

const DEFAULT_SETTINGS = {
  enabled: true,
  fallbackEnabled: true,
  clickMode: "quick",
  disabledHosts: [],
};

const YOUTUBE_COOKIE_NAMES = new Set([
  "SID",
  "SSID",
  "HSID",
  "APISID",
  "SAPISID",
  "SIDCC",
  "OSID",
  "__Secure-OSID",
  "__Secure-1PSID",
  "__Secure-3PSID",
  "__Secure-1PSIDTS",
  "__Secure-3PSIDTS",
  "__Secure-1PSIDCC",
  "__Secure-3PSIDCC",
  "__Secure-1PAPISID",
  "__Secure-3PAPISID",
  "LOGIN_INFO",
  "PREF",
  "SOCS",
  "YSC",
  "VISITOR_INFO1_LIVE",
  "VISITOR_PRIVACY_METADATA",
  "AEC",
  "NID",
]);

const COOKIE_SITES = [
  {
    id: "reddit",
    label: "Reddit",
    kind: "redditCookies",
    domains: ["reddit.com"],
    names: new Set(["reddit_session"]),
  },
  {
    id: "twitter",
    label: "X / Twitter",
    kind: "twitterCookies",
    domains: ["x.com"],
    names: new Set(["auth_token", "ct0"]),
  },
  {
    id: "youtube",
    label: "YouTube",
    kind: "youtubeCookies",
    domains: ["youtube.com", "google.com", "googleusercontent.com"],
    names: YOUTUBE_COOKIE_NAMES,
  },
  {
    id: "instagram",
    label: "Instagram",
    kind: "instagramCookies",
    domains: ["instagram.com"],
    names: new Set([
      "sessionid", "ds_user_id", "csrftoken", "ig_did", "mid", "rur", "datr",
    ]),
  },
];

let syncInFlight = null;
let syncRequested = false;
let cookieSyncSummary = {};
let twitterDownloadedPosts = null;
let lastActiveCount = 0;
let badgePollTimer = null;
let badgeClearTimer = null;
let badgePollTicks = 0;

function normalizeSettings(raw) {
  const input = raw && typeof raw === "object" ? raw : {};
  const disabledHosts = Array.isArray(input.disabledHosts)
    ? Array.from(
        new Set(
          input.disabledHosts
            .filter((item) => typeof item === "string")
            .map((item) => item.trim().toLowerCase())
            .filter(Boolean)
        )
      )
    : [];
  return {
    enabled: input.enabled !== false,
    fallbackEnabled: input.fallbackEnabled !== false,
    clickMode: input.clickMode === "picker" ? "picker" : "quick",
    disabledHosts,
  };
}

async function getSettings() {
  if (!chrome.storage?.local?.get) {
    return { ...DEFAULT_SETTINGS, disabledHosts: [] };
  }
  try {
    const stored = await chrome.storage.local.get(SETTINGS_STORAGE_KEY);
    return normalizeSettings(stored?.[SETTINGS_STORAGE_KEY]);
  } catch {
    return { ...DEFAULT_SETTINGS, disabledHosts: [] };
  }
}

async function updateSettings(patch) {
  const current = await getSettings();
  const next = normalizeSettings({ ...current, ...(patch || {}) });
  if (chrome.storage?.local?.set) {
    await chrome.storage.local.set({ [SETTINGS_STORAGE_KEY]: next }).catch(() => undefined);
  }
  return next;
}

async function persistCookieSyncSummary() {
  if (!chrome.storage?.local?.set) return;
  await chrome.storage.local
    .set({ [COOKIE_STATUS_STORAGE_KEY]: cookieSyncSummary })
    .catch(() => undefined);
}

async function loadCookieSyncSummary() {
  if (Object.keys(cookieSyncSummary).length > 0) {
    return cookieSyncSummary;
  }
  if (!chrome.storage?.local?.get) return cookieSyncSummary;
  try {
    const stored = await chrome.storage.local.get(COOKIE_STATUS_STORAGE_KEY);
    if (stored?.[COOKIE_STATUS_STORAGE_KEY]) {
      cookieSyncSummary = stored[COOKIE_STATUS_STORAGE_KEY];
    }
  } catch {
    // Ignore storage read failures in restricted environments.
  }
  return cookieSyncSummary;
}

function isAllowedDomain(site, domain) {
  return site.domains.some((base) => domain === base || domain.endsWith(`.${base}`));
}

async function collectCookies(site) {
  const cookies = [];
  const seen = new Set();
  for (const domain of site.domains) {
    let batch;
    try {
      batch = await chrome.cookies.getAll({ domain });
    } catch {
      continue;
    }
    for (const cookie of batch) {
      const normalized = cookie.domain.replace(/^\./, "").toLowerCase();
      if (
        !isAllowedDomain(site, normalized) ||
        !site.names.has(cookie.name)
      ) {
        continue;
      }
      const key = `${cookie.storeId}:${cookie.domain}:${cookie.path}:${cookie.name}`;
      if (seen.has(key)) continue;
      seen.add(key);
      cookies.push({
        domain: cookie.domain,
        path: cookie.path,
        name: cookie.name,
        value: cookie.value,
        secure: Boolean(cookie.secure),
        hostOnly: Boolean(cookie.hostOnly),
        expirationDate: cookie.expirationDate ?? null,
      });
    }
  }
  return cookies;
}

async function syncSiteCookies(site) {
  const cookies = await collectCookies(site);
  // Empty snapshots clear sessions after logout. Each site synchronizes
  // independently so that one unavailable session does not block another.
  const response = await chrome.runtime
    .sendNativeMessage(NATIVE_HOST, {
      kind: site.kind,
      cookies,
    })
    .catch(() => undefined);

  cookieSyncSummary = {
    ...cookieSyncSummary,
    [site.id]: {
      label: site.label,
      count: cookies.length,
      synced: Boolean(response?.ok),
      updatedAt: Date.now(),
    },
  };
}

async function syncCookies() {
  syncRequested = true;
  if (syncInFlight) return syncInFlight;
  syncInFlight = (async () => {
    do {
      syncRequested = false;
      for (const site of COOKIE_SITES) {
        await syncSiteCookies(site);
      }
      await persistCookieSyncSummary();
    } while (syncRequested);
  })()
    .catch(() => undefined)
    .finally(() => {
      syncInFlight = null;
    });
  return syncInFlight;
}

function findCookieSiteForUrl(rawUrl) {
  try {
    const host = new URL(rawUrl).hostname.toLowerCase();
    if (host === "youtu.be") {
      return COOKIE_SITES.find((site) => site.id === "youtube") || null;
    }
    if (host === "twitter.com" || host.endsWith(".twitter.com")) {
      return COOKIE_SITES.find((site) => site.id === "twitter") || null;
    }
    return COOKIE_SITES.find((site) => isAllowedDomain(site, host)) || null;
  } catch {
    return null;
  }
}

function isValidHttpUrl(rawUrl) {
  if (typeof rawUrl !== "string") return false;
  try {
    const parsed = new URL(rawUrl.trim());
    return parsed.protocol === "http:" || parsed.protocol === "https:";
  } catch {
    return false;
  }
}

function extractTwitterPostId(rawUrl) {
  if (typeof rawUrl !== "string") return null;
  try {
    const parsed = new URL(rawUrl.trim());
    const host = parsed.hostname.toLowerCase();
    if (
      host !== "x.com" &&
      !host.endsWith(".x.com") &&
      host !== "twitter.com" &&
      !host.endsWith(".twitter.com")
    ) {
      return null;
    }
    const match = parsed.pathname.match(/^\/(?:[A-Za-z0-9_]+|i\/web)\/status\/(\d+)/);
    return match ? match[1] : null;
  } catch {
    return null;
  }
}

function normalizeDirectMedia(rawItems) {
  if (!Array.isArray(rawItems) || rawItems.length === 0) return [];
  const seen = new Set();
  const result = [];
  for (const item of rawItems) {
    if (!item || typeof item !== "object" || typeof item.url !== "string") continue;
    const rawUrl = item.url.trim();
    let parsed;
    try {
      parsed = new URL(rawUrl);
    } catch {
      continue;
    }
    const host = parsed.hostname.toLowerCase();
    if (parsed.protocol !== "https:" || (host !== "pbs.twimg.com" && host !== "video.twimg.com")) {
      continue;
    }
    const normalizedUrl = parsed.toString();
    if (seen.has(normalizedUrl)) continue;
    seen.add(normalizedUrl);
    const entry = { url: normalizedUrl };
    if (typeof item.filename === "string" && item.filename.trim()) {
      entry.filename = item.filename.trim().slice(0, 180);
    }
    if (item.mediaType === "image" || item.mediaType === "gif" || item.mediaType === "video") {
      entry.mediaType = item.mediaType;
    }
    if (typeof item.thumbnail === "string" && item.thumbnail.trim()) {
      try {
        const thumb = new URL(item.thumbnail.trim());
        const thumbHost = thumb.hostname.toLowerCase();
        if (
          thumb.protocol === "https:" &&
          (thumbHost === "pbs.twimg.com" || thumbHost === "video.twimg.com")
        ) {
          entry.thumbnail = thumb.toString();
        }
      } catch {
        // Ignore invalid thumbnail URLs.
      }
    }
    result.push(entry);
    if (result.length >= 20) break;
  }
  return result;
}

async function getTwitterDownloadedPosts() {
  if (Array.isArray(twitterDownloadedPosts)) {
    return twitterDownloadedPosts;
  }
  if (!chrome.storage?.local?.get) {
    twitterDownloadedPosts = [];
    return twitterDownloadedPosts;
  }
  try {
    const stored = await chrome.storage.local.get(TWITTER_DOWNLOADED_STORAGE_KEY);
    const raw = stored?.[TWITTER_DOWNLOADED_STORAGE_KEY];
    twitterDownloadedPosts = Array.isArray(raw)
      ? raw.filter((id) => typeof id === "string" && /^\d+$/.test(id)).slice(-MAX_TWITTER_DOWNLOADED_HISTORY)
      : [];
  } catch {
    twitterDownloadedPosts = [];
  }
  return twitterDownloadedPosts;
}

async function recordTwitterDownloadedPost(postId) {
  if (typeof postId !== "string" || !/^\d+$/.test(postId.trim())) {
    return getTwitterDownloadedPosts();
  }
  const cleanId = postId.trim();
  const current = await getTwitterDownloadedPosts();
  const next = current.filter((id) => id !== cleanId);
  next.push(cleanId);
  twitterDownloadedPosts = next.slice(-MAX_TWITTER_DOWNLOADED_HISTORY);
  if (chrome.storage?.local?.set) {
    await chrome.storage.local
      .set({ [TWITTER_DOWNLOADED_STORAGE_KEY]: twitterDownloadedPosts })
      .catch(() => undefined);
  }
  return twitterDownloadedPosts;
}

function isNativeHostMissingError(error) {
  const text = String(error?.message || error || "").toLowerCase();
  return (
    text.includes("native messaging host not found") ||
    text.includes("forbidden") ||
    text.includes("specified native messaging host") ||
    text.includes("access to the specified native messaging host")
  );
}

function updateActionBadge(activeCount) {
  if (!chrome.action?.setBadgeText) return;
  const count = Number.isFinite(activeCount) && activeCount > 0 ? activeCount : 0;

  if (badgeClearTimer && typeof clearTimeout === "function") {
    clearTimeout(badgeClearTimer);
    badgeClearTimer = null;
  }

  if (count > 0) {
    lastActiveCount = count;
    void chrome.action.setBadgeBackgroundColor?.({ color: "#2563eb" });
    void chrome.action.setBadgeText({ text: count > 99 ? "99+" : String(count) });
    return;
  }

  if (lastActiveCount > 0) {
    lastActiveCount = 0;
    void chrome.action.setBadgeBackgroundColor?.({ color: "#059669" });
    void chrome.action.setBadgeText({ text: "✓" });
    if (typeof setTimeout === "function") {
      badgeClearTimer = setTimeout(() => {
        badgeClearTimer = null;
        void chrome.action.setBadgeText({ text: "" });
      }, 4000);
    }
    return;
  }

  void chrome.action.setBadgeText({ text: "" });
}

function stopBadgePolling() {
  if (badgePollTimer && typeof clearInterval === "function") {
    clearInterval(badgePollTimer);
    badgePollTimer = null;
  }
  badgePollTicks = 0;
}

function startBadgePolling() {
  if (typeof setInterval !== "function" || !chrome.action?.setBadgeText) return;
  badgePollTicks = 0;
  if (badgePollTimer) return;
  badgePollTimer = setInterval(() => {
    badgePollTicks += 1;
    void chrome.runtime
      .sendNativeMessage(NATIVE_HOST, { kind: "ping" })
      .then((res) => {
        if (res?.ok && res.appRunning) {
          const count = Number(res.activeCount || 0);
          updateActionBadge(count);
          if (count === 0 && badgePollTicks >= 3) {
            stopBadgePolling();
          }
        } else if (badgePollTicks >= 6) {
          stopBadgePolling();
        }
      })
      .catch(() => {
        stopBadgePolling();
      });
    if (badgePollTicks >= 90) {
      stopBadgePolling();
    }
  }, 2000);
}

async function pingDesktopBridge() {
  try {
    const response = await chrome.runtime.sendNativeMessage(NATIVE_HOST, {
      kind: "ping",
    });
    if (response?.ok) {
      if (response.appRunning) {
        updateActionBadge(Number(response.activeCount || 0));
      }
      return {
        connected: true,
        appRunning: Boolean(response.appRunning),
        version: response.version || null,
        activeCount: Number(response.activeCount || 0),
      };
    }
    return {
      connected: false,
      appRunning: false,
      version: null,
      activeCount: 0,
      error: response?.message || "无法连接到 SuperDownloader 桥接组件",
    };
  } catch (error) {
    return {
      connected: false,
      appRunning: false,
      version: null,
      activeCount: 0,
      bridgeMissing: isNativeHostMissingError(error),
      error: isNativeHostMissingError(error)
        ? "未注册本机桥接组件，请在 SuperDownloader「设置 → 网络与登录」中点击安装/连接扩展"
        : String(error?.message || error || "无法连接到桌面端"),
    };
  }
}

async function quickDownloadInSuperDownloader(rawUrl, title, source, directMedia) {
  if (!isValidHttpUrl(rawUrl)) {
    return { ok: false, message: "仅支持 http 或 https 链接" };
  }
  const url = rawUrl.trim();
  const normalizedDirect = normalizeDirectMedia(directMedia);
  const cookieSite = findCookieSiteForUrl(url);
  if (cookieSite && normalizedDirect.length === 0) {
    await syncSiteCookies(cookieSite).catch(() => undefined);
    await persistCookieSyncSummary();
  }

  const nativePayload = {
    kind: "quickDownload",
    url,
    title: typeof title === "string" && title.trim() ? title.trim().slice(0, 200) : undefined,
    source: typeof source === "string" && source.trim() ? source.trim() : undefined,
  };
  if (normalizedDirect.length > 0) {
    nativePayload.directMedia = normalizedDirect;
  }

  try {
    const response = await chrome.runtime.sendNativeMessage(NATIVE_HOST, nativePayload);
    if (response?.ok) {
      const addedCount = normalizedDirect.length > 0 ? normalizedDirect.length : 1;
      updateActionBadge(Math.max(lastActiveCount + addedCount, addedCount));
      startBadgePolling();
      const twitterPostId = extractTwitterPostId(url);
      if (twitterPostId) {
        await recordTwitterDownloadedPost(twitterPostId);
      }
      return {
        ok: true,
        status: response.status || "queued",
        taskId: response.taskId || null,
        direct: normalizedDirect.length > 0,
        count: addedCount,
        message:
          response.message ||
          (normalizedDirect.length > 1
            ? `已极速直链加入 ${normalizedDirect.length} 个下载任务`
            : normalizedDirect.length === 1
              ? "已极速直链开始下载"
              : "已加入后台下载队列"),
      };
    }
    return {
      ok: false,
      message: response?.message || "SuperDownloader 未能加入下载队列",
    };
  } catch (error) {
    const bridgeMissing = isNativeHostMissingError(error);
    return {
      ok: false,
      bridgeMissing,
      message: bridgeMissing
        ? "未连接到 SuperDownloader，请先在桌面端「设置 → 网络与登录」中连接浏览器扩展"
        : `发送失败：${error?.message || String(error)}`,
    };
  }
}

async function openUrlInSuperDownloader(rawUrl, source) {
  if (!isValidHttpUrl(rawUrl)) {
    return { ok: false, message: "仅支持 http 或 https 链接" };
  }
  const url = rawUrl.trim();
  const cookieSite = findCookieSiteForUrl(url);
  if (cookieSite) {
    await syncSiteCookies(cookieSite).catch(() => undefined);
    await persistCookieSyncSummary();
  }

  try {
    const response = await chrome.runtime.sendNativeMessage(NATIVE_HOST, {
      kind: "openUrl",
      url,
      source: typeof source === "string" && source.trim() ? source.trim() : undefined,
    });
    if (response?.ok) {
      return {
        ok: true,
        status: response.status || "sent",
        message: response.message || "已在 SuperDownloader 中打开解析",
      };
    }
    return {
      ok: false,
      message: response?.message || "SuperDownloader 未能接收该链接",
    };
  } catch (error) {
    const bridgeMissing = isNativeHostMissingError(error);
    return {
      ok: false,
      bridgeMissing,
      message: bridgeMissing
        ? "未连接到 SuperDownloader，请先在桌面端「设置 → 网络与登录」中连接浏览器扩展"
        : `发送失败：${error?.message || String(error)}`,
    };
  }
}

async function getTasksFromDesktop(limit = 12) {
  try {
    const response = await chrome.runtime.sendNativeMessage(NATIVE_HOST, {
      kind: "getTasks",
      limit,
    });
    if (response?.ok) {
      const activeCount = Number(response.activeCount || 0);
      if (response.appRunning) {
        updateActionBadge(activeCount);
        if (activeCount > 0) startBadgePolling();
      }
      return {
        ok: true,
        appRunning: Boolean(response.appRunning),
        activeCount,
        tasks: Array.isArray(response.tasks) ? response.tasks : [],
      };
    }
    return { ok: false, appRunning: false, activeCount: 0, tasks: [] };
  } catch (error) {
    return {
      ok: false,
      appRunning: false,
      activeCount: 0,
      tasks: [],
      bridgeMissing: isNativeHostMissingError(error),
    };
  }
}

async function runTaskAction(action, taskId) {
  try {
    const response = await chrome.runtime.sendNativeMessage(NATIVE_HOST, {
      kind: "taskAction",
      action,
      taskId: taskId || undefined,
    });
    if (response?.ok) {
      if (action === "retry") startBadgePolling();
      return { ok: true };
    }
    return { ok: false, message: response?.message || "操作失败" };
  } catch (error) {
    return { ok: false, message: String(error?.message || error || "无法连接到桌面端") };
  }
}

function registerContextMenus() {
  if (!chrome.contextMenus?.removeAll || !chrome.contextMenus?.create) return;
  try {
    chrome.contextMenus.removeAll(() => {
      chrome.contextMenus.create({
        id: "sd-quick-download-page",
        title: "SuperDownloader 一键后台下载当前页",
        contexts: ["page"],
      });
      chrome.contextMenus.create({
        id: "sd-quick-download-link",
        title: "SuperDownloader 一键后台下载此链接",
        contexts: ["link", "video", "audio"],
      });
      chrome.contextMenus.create({
        id: "sd-open-picker",
        title: "在 SuperDownloader 中选择画质...",
        contexts: ["page", "link", "video", "audio"],
      });
    });
  } catch {
    // Ignore context menu setup errors in unsupported contexts.
  }
}

chrome.runtime.onInstalled.addListener(() => {
  registerContextMenus();
  void syncCookies();
});
chrome.runtime.onStartup.addListener(() => void syncCookies());
chrome.tabs?.onActivated.addListener(() => void syncCookies());
chrome.cookies.onChanged.addListener(({ cookie }) => {
  const domain = cookie.domain.replace(/^\./, "").toLowerCase();
  if (
    COOKIE_SITES.some((site) => isAllowedDomain(site, domain) && site.names.has(cookie.name))
  ) {
    void syncCookies();
  }
});
chrome.alarms.create("sync-browser-cookies", { periodInMinutes: 5 });
chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === "sync-browser-cookies") void syncCookies();
});

chrome.contextMenus?.onClicked?.addListener((info, tab) => {
  if (info.menuItemId === "sd-open-picker") {
    const targetUrl = info.linkUrl || info.srcUrl || info.pageUrl || tab?.url;
    if (targetUrl) void openUrlInSuperDownloader(targetUrl, "context-menu");
    return;
  }
  const targetUrl =
    info.menuItemId === "sd-quick-download-link"
      ? info.linkUrl || info.srcUrl || info.pageUrl || tab?.url
      : info.pageUrl || tab?.url;
  if (targetUrl) {
    void quickDownloadInSuperDownloader(targetUrl, tab?.title, "context-menu");
  }
});

chrome.runtime?.onMessage?.addListener((message, _sender, sendResponse) => {
  if (!message || typeof message !== "object") return false;

  if (message.type === "quickDownload") {
    void quickDownloadInSuperDownloader(
      message.url,
      message.title,
      message.source,
      message.directMedia
    ).then(sendResponse);
    return true;
  }

  if (message.type === "getTwitterDownloadedPosts") {
    void getTwitterDownloadedPosts().then((postIds) => sendResponse({ ok: true, postIds }));
    return true;
  }

  if (message.type === "markTwitterPostDownloaded") {
    void recordTwitterDownloadedPost(message.postId).then((postIds) =>
      sendResponse({ ok: true, postIds })
    );
    return true;
  }

  if (message.type === "openInSuperDownloader") {
    void openUrlInSuperDownloader(message.url, message.source).then(sendResponse);
    return true;
  }

  if (message.type === "getTasks") {
    void getTasksFromDesktop(message.limit || 12).then(sendResponse);
    return true;
  }

  if (message.type === "taskAction") {
    void runTaskAction(message.action, message.taskId).then(sendResponse);
    return true;
  }

  if (message.type === "getStatus") {
    void (async () => {
      const [bridge, settings, cookieSync, tasksRes] = await Promise.all([
        pingDesktopBridge(),
        getSettings(),
        loadCookieSyncSummary(),
        getTasksFromDesktop(10),
      ]);
      sendResponse({
        ok: true,
        bridge,
        settings,
        cookieSync,
        tasks: tasksRes.tasks || [],
        activeCount: tasksRes.activeCount || 0,
      });
    })();
    return true;
  }

  if (message.type === "syncCookiesNow") {
    void (async () => {
      await syncCookies();
      sendResponse({ ok: true, cookieSync: await loadCookieSyncSummary() });
    })();
    return true;
  }

  if (message.type === "getSettings") {
    void getSettings().then((settings) => sendResponse({ ok: true, settings }));
    return true;
  }

  if (message.type === "updateSettings") {
    void updateSettings(message.patch).then((settings) => sendResponse({ ok: true, settings }));
    return true;
  }

  return false;
});
