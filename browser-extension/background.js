const NATIVE_HOST = "com.luhui.super_downloader.cookie_host";
const SETTINGS_STORAGE_KEY = "sd_extension_settings";
const COOKIE_STATUS_STORAGE_KEY = "sd_cookie_sync_status";
const TWITTER_DOWNLOADED_STORAGE_KEY = "sd_twitter_downloaded_posts";
const MAX_TWITTER_DOWNLOADED_HISTORY = 5000;
const DOWNLOADED_MEDIA_STORAGE_KEY = "sd_downloaded_media_keys";
const MAX_DOWNLOADED_MEDIA_HISTORY = 5000;

const DEFAULT_SETTINGS = {
  enabled: true,
  fallbackEnabled: true,
  clickMode: "quick",
  disabledHosts: [],
  downloadTakeover: true,
  takeoverMinSizeMb: 50,
  streamSniffing: true,
};

const MAX_SNIFFED_STREAMS_PER_TAB = 20;
const MAX_SNIFFED_TABS = 50;
const MIN_DIRECT_VIDEO_BYTES = 512 * 1024;
const IGNORED_TAKEOVER_EXTENSIONS = new Set([
  ".crx",
  ".html",
  ".htm",
  ".mhtml",
  ".xhtml",
  ".svg",
]);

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
  {
    id: "bilibili",
    label: "哔哩哔哩",
    kind: "bilibiliCookies",
    domains: ["bilibili.com"],
    names: new Set([
      "SESSDATA",
      "bili_jct",
      "DedeUserID",
      "DedeUserID__ckMd5",
      "buvid3",
      "buvid4",
      "b_nut",
      "CURRENT_FNVAL",
      "CURRENT_QUALITY",
      "rpdid",
      "PVID",
      "sid",
    ]),
  },
  {
    id: "douyin",
    label: "抖音",
    kind: "douyinCookies",
    domains: ["douyin.com", "iesdouyin.com"],
    names: new Set([
      "sessionid",
      "sessionid_ss",
      "ttwid",
      "msToken",
      "odin_tt",
      "passport_csrf_token",
      "passport_csrf_token_default",
      "s_v_web_id",
      "uid_tt",
      "uid_tt_ss",
      "sid_tt",
      "sid_guard",
      "UIFID",
      "UIFID_TEMP",
      "__ac_nonce",
      "__ac_signature",
    ]),
  },
  {
    id: "xiaohongshu",
    label: "小红书",
    kind: "xiaohongshuCookies",
    domains: ["xiaohongshu.com"],
    names: new Set([
      "a1",
      "web_session",
      "webId",
      "gid",
      "xsecappid",
      "loadts",
      "webBuild",
      "abRequestId",
      "unread",
    ]),
  },
  {
    id: "threads",
    label: "Threads",
    kind: "threadsCookies",
    domains: ["threads.net", "threads.com"],
    names: new Set([
      "sessionid",
      "ds_user_id",
      "csrftoken",
      "ig_did",
      "mid",
      "rur",
      "datr",
    ]),
  },
  {
    id: "weibo",
    label: "微博",
    kind: "weiboCookies",
    domains: ["weibo.com", "weibo.cn", "sina.com.cn"],
    names: new Set([
      "SUB",
      "SUBP",
      "SSOLoginState",
      "ALF",
      "SCF",
      "XSRF-TOKEN",
      "WBPSESS",
      "MLOGIN",
      "_T_WM",
      "M_WEIBOCN_PARAMS",
    ]),
  },
  {
    id: "tiktok",
    label: "TikTok",
    kind: "tiktokCookies",
    domains: ["tiktok.com"],
    names: new Set([
      "sessionid",
      "sessionid_ss",
      "sid_tt",
      "sid_guard",
      "uid_tt",
      "uid_tt_ss",
      "tt_csrf_token",
      "ttwid",
      "msToken",
      "odin_tt",
      "passport_csrf_token",
      "s_v_web_id",
    ]),
  },
  {
    id: "kuaishou",
    label: "快手",
    kind: "kuaishouCookies",
    domains: ["kuaishou.com", "gifshow.com", "chenzhongtech.com"],
    names: new Set([
      "kuaishou.server.web_st",
      "kuaishou.server.web_ph",
      "passToken",
      "userId",
      "did",
      "didv",
      "kpf",
      "kpn",
      "clientid",
    ]),
  },
  {
    id: "pinterest",
    label: "Pinterest",
    kind: "pinterestCookies",
    domains: ["pinterest.com"],
    names: new Set([
      "_pinterest_sess",
      "_auth",
      "csrftoken",
      "_routing_id",
    ]),
  },
];

let syncInFlight = null;
let syncRequested = false;
let cookieSyncSummary = {};
let twitterDownloadedPosts = null;
let downloadedMediaKeys = null;
let desktopHistorySeeded = false;
let lastActiveCount = 0;
let badgePollTimer = null;
let badgeClearTimer = null;
let badgePollTicks = 0;
let cachedSettings = { ...DEFAULT_SETTINGS, disabledHosts: [] };
const tabSniffedStreams = new Map();
const recentRequestReferers = new Map();
const takenOverDownloadIds = new Set();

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
  const rawMinMb = Number(input.takeoverMinSizeMb);
  const takeoverMinSizeMb =
    Number.isFinite(rawMinMb) && rawMinMb >= 5 && rawMinMb <= 2048
      ? Math.round(rawMinMb)
      : DEFAULT_SETTINGS.takeoverMinSizeMb;
  return {
    enabled: input.enabled !== false,
    fallbackEnabled: input.fallbackEnabled !== false,
    clickMode: input.clickMode === "picker" ? "picker" : "quick",
    disabledHosts,
    downloadTakeover: input.downloadTakeover !== false,
    takeoverMinSizeMb,
    streamSniffing: input.streamSniffing !== false,
  };
}

async function getSettings() {
  if (!chrome.storage?.local?.get) {
    cachedSettings = { ...DEFAULT_SETTINGS, disabledHosts: [] };
    return cachedSettings;
  }
  try {
    const stored = await chrome.storage.local.get(SETTINGS_STORAGE_KEY);
    cachedSettings = normalizeSettings(stored?.[SETTINGS_STORAGE_KEY]);
    return cachedSettings;
  } catch {
    cachedSettings = { ...DEFAULT_SETTINGS, disabledHosts: [] };
    return cachedSettings;
  }
}

async function updateSettings(patch) {
  const current = await getSettings();
  const next = normalizeSettings({ ...current, ...(patch || {}) });
  cachedSettings = next;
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
    if (host === "b23.tv" || host.endsWith(".b23.tv")) {
      return COOKIE_SITES.find((site) => site.id === "bilibili") || null;
    }
    if (host === "xhslink.com" || host.endsWith(".xhslink.com") || host === "xhslink.cn" || host.endsWith(".xhslink.cn")) {
      return COOKIE_SITES.find((site) => site.id === "xiaohongshu") || null;
    }
    if (host === "pin.it" || host.endsWith(".pin.it")) {
      return COOKIE_SITES.find((site) => site.id === "pinterest") || null;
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

function matchesDomainHost(hostname, domain) {
  const host = (hostname || "").toLowerCase();
  return host === domain || host.endsWith(`.${domain}`);
}

function extractDownloadedMediaKey(rawInput) {
  if (typeof rawInput !== "string" || !rawInput.trim()) return null;
  const trimmed = rawInput.trim();
  if (/^(?:youtube|bilibili|instagram|twitter|reddit|douyin|xiaohongshu|url):.+/.test(trimmed)) {
    return trimmed;
  }
  let parsed;
  try {
    parsed = new URL(trimmed);
  } catch {
    return null;
  }
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
    return null;
  }
  const host = parsed.hostname.toLowerCase();
  const path = parsed.pathname;

  if (matchesDomainHost(host, "youtube.com") || host === "youtu.be") {
    if (host === "youtu.be") {
      const shortId = path.replace(/^\/+/, "").split("/")[0];
      if (shortId && /^[A-Za-z0-9_-]{6,}$/.test(shortId)) {
        return `youtube:${shortId}`;
      }
    }
    if (path === "/watch") {
      const videoId = parsed.searchParams.get("v");
      if (videoId && /^[A-Za-z0-9_-]+$/.test(videoId)) {
        return `youtube:${videoId}`;
      }
    }
    const ytPathMatch = path.match(/^\/(?:shorts|live|embed)\/([A-Za-z0-9_-]+)/);
    if (ytPathMatch) {
      return `youtube:${ytPathMatch[1]}`;
    }
  }

  if (matchesDomainHost(host, "bilibili.com")) {
    const bvMatch = path.match(/^\/video\/((?:BV|av)[A-Za-z0-9]+)/i);
    if (bvMatch) {
      const page = parsed.searchParams.get("p");
      const pageSuffix = page && /^\d+$/.test(page) && Number(page) > 1 ? `:p${Number(page)}` : "";
      return `bilibili:${bvMatch[1]}${pageSuffix}`;
    }
    const bangumiMatch = path.match(/^\/bangumi\/play\/((?:ep|ss)\d+)/i);
    if (bangumiMatch) {
      return `bilibili:${bangumiMatch[1].toLowerCase()}`;
    }
  }

  if (matchesDomainHost(host, "instagram.com")) {
    const igMatch = path.match(/^\/(?:[^/]+\/)?(?:p|reel|reels|tv)\/([A-Za-z0-9_-]+)/);
    if (igMatch) {
      const imgIndex = parsed.searchParams.get("img_index");
      const idxSuffix = imgIndex && /^\d+$/.test(imgIndex) && Number(imgIndex) > 0 ? `:i${Number(imgIndex)}` : "";
      return `instagram:${igMatch[1]}${idxSuffix}`;
    }
  }

  if (matchesDomainHost(host, "x.com") || matchesDomainHost(host, "twitter.com")) {
    const twMatch = path.match(/^\/(?:[A-Za-z0-9_]+|i\/web)\/status\/(\d+)/);
    if (twMatch) {
      return `twitter:${twMatch[1]}`;
    }
  }

  if (matchesDomainHost(host, "reddit.com")) {
    const rdMatch = path.match(/\/comments\/([A-Za-z0-9]+)/);
    if (rdMatch) {
      return `reddit:${rdMatch[1].toLowerCase()}`;
    }
    const rdShare = path.match(/\/s\/([A-Za-z0-9]+)/);
    if (rdShare) {
      return `reddit:s:${rdShare[1]}`;
    }
  }

  if (matchesDomainHost(host, "douyin.com") || matchesDomainHost(host, "iesdouyin.com")) {
    const modalId = parsed.searchParams.get("modal_id");
    if (modalId && /^\d+$/.test(modalId)) {
      return `douyin:${modalId}`;
    }
    const dyMatch = path.match(/^\/(?:video|note)\/(\d+)/);
    if (dyMatch) {
      return `douyin:${dyMatch[1]}`;
    }
  }

  if (matchesDomainHost(host, "xiaohongshu.com")) {
    const xhsMatch = path.match(/^\/(?:explore|discovery\/item)\/([A-Za-z0-9]+)/);
    if (xhsMatch) {
      return `xiaohongshu:${xhsMatch[1]}`;
    }
  }

  const clean = new URL(parsed.pathname.replace(/\/+$/, "") || "/", `${parsed.protocol}//${host}`);
  const keptParams = [];
  for (const [key, value] of parsed.searchParams.entries()) {
    const lower = key.toLowerCase();
    if (
      lower.startsWith("utm_") ||
      ["fbclid", "gclid", "si", "feature", "spm_id_from", "vd_source", "pp", "t"].includes(lower)
    ) {
      continue;
    }
    keptParams.push([key, value]);
  }
  keptParams.sort(([a], [b]) => a.localeCompare(b));
  for (const [key, value] of keptParams) {
    clean.searchParams.append(key, value);
  }
  return `url:${clean.toString()}`;
}

async function getDownloadedMediaKeys() {
  if (Array.isArray(downloadedMediaKeys)) {
    return downloadedMediaKeys;
  }
  if (!chrome.storage?.local?.get) {
    downloadedMediaKeys = [];
    return downloadedMediaKeys;
  }
  try {
    const stored = await chrome.storage.local.get(DOWNLOADED_MEDIA_STORAGE_KEY);
    const raw = stored?.[DOWNLOADED_MEDIA_STORAGE_KEY];
    downloadedMediaKeys = Array.isArray(raw)
      ? raw.filter((item) => typeof item === "string" && item.trim()).slice(-MAX_DOWNLOADED_MEDIA_HISTORY)
      : [];
  } catch {
    downloadedMediaKeys = [];
  }
  return downloadedMediaKeys;
}

async function recordDownloadedMediaKeys(rawInputs) {
  const entries = Array.isArray(rawInputs) ? rawInputs : [rawInputs];
  const validKeys = [];
  for (const item of entries) {
    const key = extractDownloadedMediaKey(item);
    if (key) validKeys.push(key);
  }
  if (validKeys.length === 0) {
    return getDownloadedMediaKeys();
  }
  const current = await getDownloadedMediaKeys();
  const seen = new Set(validKeys);
  const next = current.filter((key) => !seen.has(key));
  for (const key of Array.from(seen)) {
    next.push(key);
  }
  const trimmed = next.slice(-MAX_DOWNLOADED_MEDIA_HISTORY);
  const changed =
    trimmed.length !== current.length ||
    trimmed.some((key, index) => key !== current[index]);
  downloadedMediaKeys = trimmed;
  if (changed && chrome.storage?.local?.set) {
    await chrome.storage.local
      .set({ [DOWNLOADED_MEDIA_STORAGE_KEY]: downloadedMediaKeys })
      .catch(() => undefined);
  }
  return downloadedMediaKeys;
}

async function recordDownloadedMediaKey(rawInput) {
  return recordDownloadedMediaKeys([rawInput]);
}

async function seedDownloadedKeysFromTasks(tasks) {
  if (!Array.isArray(tasks) || tasks.length === 0) return;
  const urls = [];
  for (const task of tasks) {
    if (!task || typeof task.url !== "string") continue;
    const status = String(task.status || "").toLowerCase();
    if (status === "completed" || status === "downloading" || status === "pending") {
      urls.push(task.url);
    }
  }
  if (urls.length > 0) {
    await recordDownloadedMediaKeys(urls);
  }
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

async function quickDownloadInSuperDownloader(rawUrl, title, source, directMedia, referer) {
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
  if (isValidHttpUrl(referer)) {
    nativePayload.referer = referer.trim();
  }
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
      await recordDownloadedMediaKey(url);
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
      await recordDownloadedMediaKey(url);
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
      const tasks = Array.isArray(response.tasks) ? response.tasks : [];
      if (tasks.length > 0) {
        await seedDownloadedKeysFromTasks(tasks);
      }
      return {
        ok: true,
        appRunning: Boolean(response.appRunning),
        activeCount,
        tasks,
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

function extractBasename(rawPath) {
  if (typeof rawPath !== "string") return "";
  const cleaned = rawPath.trim().replace(/[\\]+/g, "/");
  if (!cleaned) return "";
  const segments = cleaned.split("/").filter(Boolean);
  const last = segments.length > 0 ? segments[segments.length - 1] : "";
  return last === "." || last === ".." ? "" : last;
}

function splitHeaderParams(input) {
  const parts = [];
  let start = 0;
  let inQuotes = false;
  let escaped = false;
  for (let i = 0; i < input.length; i += 1) {
    const ch = input[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (inQuotes && ch === "\\") {
      escaped = true;
      continue;
    }
    if (ch === '"') {
      inQuotes = !inQuotes;
      continue;
    }
    if (ch === ";" && !inQuotes) {
      parts.push(input.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(input.slice(start));
  return parts;
}

function unquoteHeaderValue(value) {
  const trimmed = value.trim();
  if (trimmed.length >= 2 && trimmed.startsWith('"') && trimmed.endsWith('"')) {
    return trimmed.slice(1, -1).replace(/\\(.)/g, "$1");
  }
  return trimmed;
}

function parseContentDispositionFilename(rawHeader) {
  if (typeof rawHeader !== "string" || !rawHeader.trim()) return "";
  let extendedFilename = "";
  let plainFilename = "";
  for (const part of splitHeaderParams(rawHeader)) {
    const eqIndex = part.indexOf("=");
    if (eqIndex < 0) continue;
    const key = part.slice(0, eqIndex).trim().toLowerCase();
    const rawVal = part.slice(eqIndex + 1).trim();
    if (!rawVal) continue;
    if (key === "filename*") {
      const unquoted = unquoteHeaderValue(rawVal);
      const firstQuote = unquoted.indexOf("'");
      const secondQuote = firstQuote >= 0 ? unquoted.indexOf("'", firstQuote + 1) : -1;
      if (secondQuote >= 0) {
        const encoded = unquoted.slice(secondQuote + 1);
        const decoded = extractBasename(decodeURIComponentSafe(encoded));
        if (decoded) extendedFilename = decoded;
      }
    } else if (key === "filename" && !plainFilename) {
      const unquoted = unquoteHeaderValue(rawVal);
      const decoded = unquoted.includes("%") ? decodeURIComponentSafe(unquoted) : unquoted;
      plainFilename = extractBasename(decoded);
    }
  }
  return extendedFilename || plainFilename;
}

function extractFilenameFromUrlQuery(rawUrl) {
  if (!isValidHttpUrl(rawUrl)) return "";
  try {
    const parsed = new URL(rawUrl.trim());
    let fallback = "";
    for (const [key, value] of parsed.searchParams.entries()) {
      const trimmed = value.trim();
      if (!trimmed) continue;
      const lowerKey = key.toLowerCase();
      if (
        lowerKey === "response-content-disposition" ||
        lowerKey === "rscd" ||
        lowerKey === "content-disposition"
      ) {
        const parsedName = parseContentDispositionFilename(trimmed);
        if (parsedName) return parsedName;
      } else if (!fallback && (lowerKey === "attname" || lowerKey === "filename")) {
        fallback = extractBasename(trimmed);
      }
    }
    return fallback;
  } catch {
    return "";
  }
}

const SCRIPT_PAGE_EXTENSIONS = new Set([
  ".php",
  ".asp",
  ".aspx",
  ".jsp",
  ".cgi",
  ".do",
  ".action",
  ".html",
  ".htm",
  ".xhtml",
  ".mhtml",
]);

function extractPathExtension(name) {
  const dot = name.lastIndexOf(".");
  if (dot <= 0 || dot === name.length - 1) return "";
  return name.slice(dot).toLowerCase();
}

function resolveTakeoverFilename(item) {
  if (!item) return "";
  const directName = extractBasename(item.filename || "");
  if (directName) return directName;

  const fromFinalQuery = extractFilenameFromUrlQuery(item.finalUrl);
  if (fromFinalQuery) return fromFinalQuery;

  const fromUrlQuery = extractFilenameFromUrlQuery(item.url);
  if (fromUrlQuery) return fromUrlQuery;

  if (isValidHttpUrl(item.finalUrl) && isValidHttpUrl(item.url) && item.finalUrl !== item.url) {
    try {
      const finalBase = extractBasename(decodeURIComponentSafe(new URL(item.finalUrl).pathname));
      const origBase = extractBasename(decodeURIComponentSafe(new URL(item.url).pathname));
      const finalExt = extractPathExtension(finalBase);
      const origExt = extractPathExtension(origBase);
      if (!finalExt && origExt && !SCRIPT_PAGE_EXTENSIONS.has(origExt)) {
        return origBase;
      }
    } catch {
      // Ignore malformed URLs.
    }
  }
  return "";
}

function rememberTakenOverDownload(id) {
  if (typeof id !== "number") return;
  if (takenOverDownloadIds.size >= 200) {
    const oldest = takenOverDownloadIds.values().next().value;
    if (oldest !== undefined) takenOverDownloadIds.delete(oldest);
  }
  takenOverDownloadIds.add(id);
}

function shouldTakeoverDownload(item, settings) {
  if (!item || !settings?.downloadTakeover) return false;
  if (item.byExtensionId) return false;
  if (typeof item.id === "number" && takenOverDownloadIds.has(item.id)) return false;
  const candidateUrl =
    typeof item.finalUrl === "string" && item.finalUrl.trim()
      ? item.finalUrl.trim()
      : typeof item.url === "string"
        ? item.url.trim()
        : "";
  if (!isValidHttpUrl(candidateUrl)) return false;

  let parsed;
  try {
    parsed = new URL(candidateUrl);
  } catch {
    return false;
  }
  const host = parsed.hostname.toLowerCase();
  if (Array.isArray(settings.disabledHosts) && settings.disabledHosts.includes(host)) {
    return false;
  }
  const originalHost = (() => {
    try {
      return isValidHttpUrl(item.url) ? new URL(item.url.trim()).hostname.toLowerCase() : "";
    } catch {
      return "";
    }
  })();
  if (
    originalHost &&
    Array.isArray(settings.disabledHosts) &&
    settings.disabledHosts.includes(originalHost)
  ) {
    return false;
  }
  const referrerHost = (() => {
    try {
      return item.referrer ? new URL(item.referrer).hostname.toLowerCase() : "";
    } catch {
      return "";
    }
  })();
  if (
    referrerHost &&
    Array.isArray(settings.disabledHosts) &&
    settings.disabledHosts.includes(referrerHost)
  ) {
    return false;
  }

  const sizeBytes = Number(
    Number.isFinite(Number(item.fileSize)) && Number(item.fileSize) > 0
      ? item.fileSize
      : item.totalBytes
  );
  const minBytes = Math.max(5, Number(settings.takeoverMinSizeMb || 50)) * 1024 * 1024;
  if (!Number.isFinite(sizeBytes) || sizeBytes < minBytes) {
    return false;
  }

  const fileName = (resolveTakeoverFilename(item) || extractBasename(parsed.pathname)).toLowerCase();
  for (const ext of IGNORED_TAKEOVER_EXTENSIONS) {
    if (fileName.endsWith(ext)) {
      return false;
    }
  }
  return true;
}

async function handleDownloadCreated(item) {
  const settings = await getSettings();
  if (!shouldTakeoverDownload(item, settings)) {
    return { takenOver: false };
  }

  const url = (item.finalUrl || item.url || "").trim();
  const filename = resolveTakeoverFilename(item);
  try {
    const response = await chrome.runtime.sendNativeMessage(NATIVE_HOST, {
      kind: "downloadFile",
      url,
      filename: filename || undefined,
    });
    if (response?.ok) {
      rememberTakenOverDownload(item.id);
      if (typeof item.id === "number") {
        await chrome.downloads?.cancel?.(item.id).catch?.(() => undefined);
        await chrome.downloads?.erase?.({ id: item.id }).catch?.(() => undefined);
      }
      updateActionBadge(Math.max(lastActiveCount + 1, 1));
      startBadgePolling();
      return { takenOver: true, taskId: response.taskId || null };
    }
    return { takenOver: false, message: response?.message };
  } catch {
    return { takenOver: false };
  }
}

function classifySniffedStream(rawUrl, contentType = "", contentLength = -1) {
  if (!isValidHttpUrl(rawUrl)) return null;
  let parsed;
  try {
    parsed = new URL(rawUrl.trim());
  } catch {
    return null;
  }
  const host = parsed.hostname.toLowerCase();
  const path = parsed.pathname.toLowerCase();
  const fullLower = parsed.toString().toLowerCase();
  const mime = String(contentType || "").split(";")[0].trim().toLowerCase();

  // Skip chunked video segments and well-known platform internal DASH chunks
  if (
    path.endsWith(".ts") ||
    path.endsWith(".m4s") ||
    path.endsWith(".vtt") ||
    path.endsWith(".srt") ||
    path.endsWith(".key") ||
    path.endsWith(".jpg") ||
    path.endsWith(".jpeg") ||
    path.endsWith(".png") ||
    path.endsWith(".webp") ||
    path.endsWith(".gif") ||
    path.endsWith(".js") ||
    path.endsWith(".css") ||
    path.endsWith(".json") ||
    path.includes("/videoplayback") ||
    host.endsWith(".googlevideo.com") ||
    host.endsWith(".bilivideo.com") ||
    host.endsWith(".bilivideo.cn")
  ) {
    return null;
  }

  let streamType = null;
  let label = "";
  if (
    path.endsWith(".m3u8") ||
    fullLower.includes(".m3u8?") ||
    mime === "application/vnd.apple.mpegurl" ||
    mime === "application/x-mpegurl" ||
    mime === "audio/mpegurl"
  ) {
    streamType = "HLS";
    label = "HLS";
  } else if (
    path.endsWith(".mpd") ||
    fullLower.includes(".mpd?") ||
    mime === "application/dash+xml"
  ) {
    streamType = "DASH";
    label = "DASH";
  } else if (path.endsWith(".flv") || mime === "video/x-flv") {
    streamType = "FLV";
    label = "FLV";
  } else if (
    path.endsWith(".mp4") ||
    path.endsWith(".m4v") ||
    path.endsWith(".mov") ||
    mime === "video/mp4"
  ) {
    if (Number.isFinite(contentLength) && contentLength > 0 && contentLength < MIN_DIRECT_VIDEO_BYTES) {
      return null;
    }
    streamType = "MP4";
    label = "MP4";
  } else if (path.endsWith(".webm") || mime === "video/webm") {
    if (Number.isFinite(contentLength) && contentLength > 0 && contentLength < MIN_DIRECT_VIDEO_BYTES) {
      return null;
    }
    streamType = "WEBM";
    label = "WebM";
  } else {
    return null;
  }

  const rawName = extractBasename(parsed.pathname);
  const name = rawName ? decodeURIComponentSafe(rawName).slice(0, 120) : `${host} (${label})`;
  return {
    url: parsed.toString(),
    streamType,
    label,
    name,
    host,
    sizeBytes: Number.isFinite(contentLength) && contentLength > 0 ? contentLength : null,
  };
}

function decodeURIComponentSafe(value) {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

function recordSniffedStream(tabId, stream, referer) {
  if (typeof tabId !== "number" || tabId < 0 || !stream) return;
  if (!cachedSettings.streamSniffing) return;

  if (!tabSniffedStreams.has(tabId) && tabSniffedStreams.size >= MAX_SNIFFED_TABS) {
    const oldestTabId = tabSniffedStreams.keys().next().value;
    if (oldestTabId !== undefined) {
      tabSniffedStreams.delete(oldestTabId);
    }
  }
  const existing = tabSniffedStreams.get(tabId) || [];
  const existingIndex = existing.findIndex((entry) => entry.url === stream.url);
  const cleanReferer = isValidHttpUrl(referer) ? referer.trim() : "";

  if (existingIndex >= 0) {
    const prev = existing[existingIndex];
    existing[existingIndex] = {
      ...prev,
      referer: prev.referer || cleanReferer || undefined,
      sizeBytes: stream.sizeBytes || prev.sizeBytes || null,
      detectedAt: Date.now(),
    };
    return;
  }

  const next = [
    {
      ...stream,
      referer: cleanReferer || undefined,
      detectedAt: Date.now(),
    },
    ...existing,
  ].slice(0, MAX_SNIFFED_STREAMS_PER_TAB);
  tabSniffedStreams.set(tabId, next);
}

function getSniffedStreamsForTab(tabId) {
  if (typeof tabId !== "number" || tabId < 0) return [];
  return tabSniffedStreams.get(tabId) || [];
}

function rememberRequestReferer(requestId, referer) {
  if (!requestId || !isValidHttpUrl(referer)) return;
  if (recentRequestReferers.size >= 300) {
    const oldestKey = recentRequestReferers.keys().next().value;
    if (oldestKey !== undefined) {
      recentRequestReferers.delete(oldestKey);
    }
  }
  recentRequestReferers.set(requestId, referer.trim());
}

function findHeaderValue(headers, targetName) {
  if (!Array.isArray(headers)) return "";
  const lower = targetName.toLowerCase();
  const matched = headers.find(
    (header) => header && typeof header.name === "string" && header.name.toLowerCase() === lower
  );
  return typeof matched?.value === "string" ? matched.value : "";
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
  void getSettings();
  void syncCookies();
});
chrome.runtime.onStartup.addListener(() => {
  void getSettings();
  void syncCookies();
});
void getSettings();
chrome.tabs?.onActivated.addListener(() => void syncCookies());
chrome.tabs?.onRemoved?.addListener((tabId) => {
  tabSniffedStreams.delete(tabId);
});
chrome.tabs?.onUpdated?.addListener((tabId, changeInfo) => {
  if (changeInfo?.status === "loading" && changeInfo.url) {
    tabSniffedStreams.delete(tabId);
  }
});
if (chrome.downloads?.onDeterminingFilename?.addListener) {
  chrome.downloads.onDeterminingFilename.addListener((item, suggest) => {
    let settled = false;
    const finish = () => {
      if (settled) return;
      settled = true;
      try {
        suggest?.();
      } catch {
        // Ignore suggest errors if Chrome already cancelled the download.
      }
    };
    void handleDownloadCreated(item).finally(finish);
    return true;
  });
} else {
  chrome.downloads?.onCreated?.addListener((item) => {
    void handleDownloadCreated(item);
  });
}
chrome.webRequest?.onBeforeSendHeaders?.addListener(
  (details) => {
    if (!details || details.tabId < 0 || !cachedSettings.streamSniffing) return;
    const referer =
      findHeaderValue(details.requestHeaders, "referer") || details.initiator || details.documentUrl || "";
    if (referer) {
      rememberRequestReferer(details.requestId, referer);
    }
    const stream = classifySniffedStream(details.url);
    if (stream) {
      recordSniffedStream(details.tabId, stream, referer);
    }
  },
  { urls: ["http://*/*", "https://*/*"] },
  ["requestHeaders", "extraHeaders"]
);
chrome.webRequest?.onHeadersReceived?.addListener(
  (details) => {
    if (!details || details.tabId < 0 || !cachedSettings.streamSniffing) return;
    const contentType = findHeaderValue(details.responseHeaders, "content-type");
    const contentLengthRaw = findHeaderValue(details.responseHeaders, "content-length");
    const contentLength = contentLengthRaw ? Number(contentLengthRaw) : -1;
    const stream = classifySniffedStream(details.url, contentType, contentLength);
    if (stream) {
      const referer =
        recentRequestReferers.get(details.requestId) || details.initiator || details.documentUrl || "";
      recordSniffedStream(details.tabId, stream, referer);
    }
    recentRequestReferers.delete(details.requestId);
  },
  { urls: ["http://*/*", "https://*/*"] },
  ["responseHeaders"]
);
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
      message.directMedia,
      message.referer
    ).then(sendResponse);
    return true;
  }

  if (message.type === "getSniffedStreams") {
    sendResponse({ ok: true, streams: getSniffedStreamsForTab(message.tabId) });
    return false;
  }

  if (message.type === "clearSniffedStreams") {
    if (typeof message.tabId === "number") {
      tabSniffedStreams.delete(message.tabId);
    }
    sendResponse({ ok: true, streams: [] });
    return false;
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

  if (message.type === "getDownloadedMediaKeys") {
    void getDownloadedMediaKeys().then((keys) => {
      sendResponse({ ok: true, keys });
      if (!desktopHistorySeeded) {
        desktopHistorySeeded = true;
        void getTasksFromDesktop(30).catch(() => undefined);
      }
    });
    return true;
  }

  if (message.type === "markMediaDownloaded") {
    void recordDownloadedMediaKey(message.key || message.url).then((keys) =>
      sendResponse({ ok: true, keys })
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
