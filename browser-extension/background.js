const NATIVE_HOST = "com.luhui.super_downloader.cookie_host";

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
    kind: "redditCookies",
    domains: ["reddit.com"],
    names: new Set(["reddit_session"]),
  },
  {
    kind: "twitterCookies",
    domains: ["x.com"],
    names: new Set(["auth_token", "ct0"]),
  },
  {
    kind: "youtubeCookies",
    domains: ["youtube.com", "google.com", "googleusercontent.com"],
    names: YOUTUBE_COOKIE_NAMES,
  },
  {
    kind: "instagramCookies",
    domains: ["instagram.com"],
    names: new Set([
      "sessionid", "ds_user_id", "csrftoken", "ig_did", "mid", "rur", "datr",
    ]),
  },
];

let syncInFlight = null;
let syncRequested = false;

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
      const domain = cookie.domain.replace(/^\./, "").toLowerCase();
      if (
        !isAllowedDomain(site, domain) ||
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

function isAllowedDomain(site, domain) {
  return site.domains.some((base) => domain === base || domain.endsWith(`.${base}`));
}

async function syncCookies() {
  syncRequested = true;
  if (syncInFlight) return syncInFlight;
  syncInFlight = (async () => {
    do {
      syncRequested = false;
      for (const site of COOKIE_SITES) {
        const cookies = await collectCookies(site);
        // Empty snapshots clear sessions after logout. Each site synchronizes
        // independently so that one unavailable session does not block another.
        await chrome.runtime.sendNativeMessage(NATIVE_HOST, {
          kind: site.kind,
          cookies,
        }).catch(() => undefined);
      }
    } while (syncRequested);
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
    COOKIE_SITES.some((site) => isAllowedDomain(site, domain) && site.names.has(cookie.name))
  ) {
    void syncCookies();
  }
});
chrome.alarms.create("sync-browser-cookies", { periodInMinutes: 5 });
chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === "sync-browser-cookies") void syncCookies();
});
