const NATIVE_HOST = "com.luhui.super_downloader.cookie_host";

const COOKIE_NAMES = new Set([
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

const COOKIE_URLS = [
  "https://www.youtube.com/",
  "https://youtube.com/",
  "https://accounts.google.com/",
  "https://www.google.com/",
];

let syncInFlight = null;

async function collectCookies() {
  const cookies = [];
  const seen = new Set();
  for (const url of COOKIE_URLS) {
    let batch;
    try {
      batch = await chrome.cookies.getAll({ url });
    } catch {
      continue;
    }
    for (const cookie of batch) {
      const domain = cookie.domain.replace(/^\./, "").toLowerCase();
      if (
        !isAllowedDomain(domain) ||
        !COOKIE_NAMES.has(cookie.name)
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

function isAllowedDomain(domain) {
  return (
    domain === "youtube.com" ||
    domain.endsWith(".youtube.com") ||
    domain === "google.com" ||
    domain.endsWith(".google.com") ||
    domain === "googleusercontent.com" ||
    domain.endsWith(".googleusercontent.com")
  );
}

async function syncCookies() {
  if (syncInFlight) return syncInFlight;
  syncInFlight = (async () => {
    const cookies = await collectCookies();
    if (!cookies.length) return;
    await chrome.runtime.sendNativeMessage(NATIVE_HOST, {
      kind: "youtubeCookies",
      cookies,
    });
  })()
    .catch(() => undefined)
    .finally(() => {
      syncInFlight = null;
    });
  return syncInFlight;
}

chrome.runtime.onInstalled.addListener(() => void syncCookies());
chrome.runtime.onStartup.addListener(() => void syncCookies());
chrome.tabs?.onActivated.addListener(() => void syncCookies());
chrome.cookies.onChanged.addListener(({ cookie }) => {
  const domain = cookie.domain.replace(/^\./, "").toLowerCase();
  if (
    isAllowedDomain(domain) &&
    COOKIE_NAMES.has(cookie.name)
  ) {
    void syncCookies();
  }
});
chrome.alarms.create("sync-youtube-cookies", { periodInMinutes: 5 });
chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === "sync-youtube-cookies") void syncCookies();
});
