(function initSuperDownloaderAdapters(root) {
  "use strict";

  const KNOWN_FALLBACK_DOMAINS = [
    "tiktok.com",
    "vimeo.com",
    "twitch.tv",
    "facebook.com",
    "fb.watch",
    "weibo.com",
    "weibo.cn",
    "zhihu.com",
    "soundcloud.com",
    "pornhub.com",
    "dailymotion.com",
    "kuaishou.com",
    "ixigua.com",
    "acfun.cn",
    "nicovideo.jp",
    "pinterest.com",
    "threads.net",
    "threads.com",
  ];

  function matchesDomain(hostname, domain) {
    const host = (hostname || "").toLowerCase();
    return host === domain || host.endsWith(`.${domain}`);
  }

  function detectSite(rawUrl) {
    let parsed;
    try {
      parsed = new URL(rawUrl);
    } catch {
      return "generic";
    }
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
      return "unsupported";
    }
    const host = parsed.hostname.toLowerCase();
    if (matchesDomain(host, "youtube.com") || host === "youtu.be") return "youtube";
    if (matchesDomain(host, "instagram.com")) return "instagram";
    if (matchesDomain(host, "x.com") || matchesDomain(host, "twitter.com")) return "twitter";
    if (matchesDomain(host, "reddit.com")) return "reddit";
    if (matchesDomain(host, "douyin.com") || matchesDomain(host, "iesdouyin.com")) return "douyin";
    if (matchesDomain(host, "bilibili.com")) return "bilibili";
    if (matchesDomain(host, "xiaohongshu.com")) return "xiaohongshu";
    if (KNOWN_FALLBACK_DOMAINS.some((domain) => matchesDomain(host, domain))) {
      return "fallback-known";
    }
    return "generic";
  }

  function resolveYouTubeUrl(locationHref, candidateHref) {
    const raw = candidateHref || locationHref;
    let parsed;
    try {
      parsed = new URL(raw, locationHref);
    } catch {
      return locationHref;
    }
    if (parsed.pathname === "/watch") {
      const videoId = parsed.searchParams.get("v");
      if (videoId) {
        const clean = new URL("https://www.youtube.com/watch");
        clean.searchParams.set("v", videoId);
        const list = parsed.searchParams.get("list");
        if (list) clean.searchParams.set("list", list);
        return clean.toString();
      }
    }
    const shortsMatch = parsed.pathname.match(/^\/shorts\/([A-Za-z0-9_-]+)/);
    if (shortsMatch) {
      return `https://www.youtube.com/shorts/${shortsMatch[1]}`;
    }
    return parsed.toString();
  }

  function resolveInstagramUrl(locationHref, candidateHref, carouselIndex) {
    let parsed;
    try {
      parsed = new URL(candidateHref || locationHref, locationHref);
    } catch {
      return locationHref;
    }
    const match = parsed.pathname.match(/^\/(?:[^/]+\/)?(p|reel|reels|tv)\/([A-Za-z0-9_-]+)/);
    if (match) {
      const kind = match[1] === "reels" ? "reel" : match[1];
      const clean = new URL(`https://www.instagram.com/${kind}/${match[2]}/`);
      const existingIndex = parsed.searchParams.get("img_index");
      if (carouselIndex && Number.isInteger(carouselIndex) && carouselIndex > 0) {
        clean.searchParams.set("img_index", String(carouselIndex));
      } else if (existingIndex) {
        clean.searchParams.set("img_index", existingIndex);
      }
      return clean.toString();
    }
    return parsed.toString();
  }

  function resolveTwitterUrl(locationHref, candidateHref) {
    let parsed;
    try {
      parsed = new URL(candidateHref || locationHref, locationHref);
    } catch {
      return locationHref;
    }
    const match = parsed.pathname.match(/^\/([A-Za-z0-9_]+|i\/web)\/status\/(\d+)/);
    if (match) {
      return `https://x.com/${match[1]}/status/${match[2]}`;
    }
    return parsed.toString();
  }

  function parseTwitterStatusUrl(locationHref, candidateHref) {
    let parsed;
    try {
      parsed = new URL(candidateHref || locationHref, locationHref);
    } catch {
      return null;
    }
    const host = parsed.hostname.toLowerCase();
    if (!matchesDomain(host, "x.com") && !matchesDomain(host, "twitter.com")) {
      return null;
    }
    const match = parsed.pathname.match(/^\/([A-Za-z0-9_]+|i\/web)\/status\/(\d+)/);
    if (!match) return null;
    const rawUser = match[1];
    return {
      userId: rawUser === "i/web" ? "x" : rawUser,
      postId: match[2],
      canonicalUrl: `https://x.com/${rawUser}/status/${match[2]}`,
    };
  }

  function normalizeTwitterImageUrl(rawUrl) {
    if (typeof rawUrl !== "string" || !rawUrl.trim()) return null;
    let parsed;
    try {
      parsed = new URL(rawUrl.trim());
    } catch {
      return null;
    }
    if (parsed.protocol !== "https:" || parsed.hostname.toLowerCase() !== "pbs.twimg.com") {
      return null;
    }
    if (!parsed.pathname.startsWith("/media/")) return null;

    parsed.pathname = parsed.pathname.replace(/:[a-z0-9]+$/i, "");
    const extFromQuery = (parsed.searchParams.get("format") || "").trim().toLowerCase();
    const extFromPathMatch = parsed.pathname.match(/\.([a-z0-9]+)$/i);
    const rawExt = extFromQuery || (extFromPathMatch ? extFromPathMatch[1].toLowerCase() : "jpg");
    const allowedExts = new Set(["jpg", "jpeg", "png", "webp", "gif", "avif"]);
    const ext = allowedExts.has(rawExt) ? (rawExt === "jpeg" ? "jpg" : rawExt) : "jpg";

    if (!extFromQuery && !extFromPathMatch) {
      parsed.searchParams.set("format", ext);
    }
    parsed.searchParams.set("name", "orig");

    const mediaKey = parsed.pathname.replace(/\.[a-z0-9]+$/i, "");
    return {
      url: parsed.toString(),
      ext,
      key: `img:${mediaKey}`,
      mediaType: "image",
    };
  }

  function normalizeTwitterGifUrl(rawUrl) {
    if (typeof rawUrl !== "string" || !rawUrl.trim()) return null;
    let parsed;
    try {
      parsed = new URL(rawUrl.trim());
    } catch {
      return null;
    }
    if (parsed.protocol !== "https:") return null;
    const host = parsed.hostname.toLowerCase();

    if (host === "video.twimg.com" && parsed.pathname.startsWith("/tweet_video/")) {
      const segment = parsed.pathname.split("/").filter(Boolean).pop() || "";
      const gifId = segment.replace(/\.[a-z0-9]+$/i, "");
      if (!gifId) return null;
      return {
        url: `https://video.twimg.com/tweet_video/${gifId}.mp4`,
        ext: "mp4",
        key: `gif:${gifId}`,
        mediaType: "gif",
      };
    }

    if (host === "pbs.twimg.com" && parsed.pathname.startsWith("/tweet_video_thumb/")) {
      const cleanPath = parsed.pathname.replace(/:[a-z0-9]+$/i, "");
      const segment = cleanPath.split("/").filter(Boolean).pop() || "";
      const gifId = segment.replace(/\.[a-z0-9]+$/i, "");
      if (!gifId) return null;
      return {
        url: `https://video.twimg.com/tweet_video/${gifId}.mp4`,
        ext: "mp4",
        key: `gif:${gifId}`,
        mediaType: "gif",
        thumbnail: parsed.toString(),
      };
    }

    return null;
  }

  function buildTwitterDirectFilename({ userId, postId, mediaType, index, ext }) {
    const safeUser = String(userId || "x").replace(/[^A-Za-z0-9_.-]/g, "") || "x";
    const safePost = String(postId || "post").replace(/[^0-9A-Za-z_-]/g, "") || "post";
    const label = mediaType === "gif" ? "gif" : "img";
    const safeIndex = Number.isInteger(index) && index > 0 ? index : 1;
    const safeExt = String(ext || (mediaType === "gif" ? "mp4" : "jpg"))
      .toLowerCase()
      .replace(/[^a-z0-9]/g, "") || "jpg";
    return `${safeUser}-${safePost}-${label}${safeIndex}.${safeExt}`;
  }

  function resolveRedditUrl(locationHref, permalink) {
    let parsed;
    try {
      parsed = new URL(permalink || locationHref, "https://www.reddit.com");
    } catch {
      return locationHref;
    }
    if (matchesDomain(parsed.hostname, "reddit.com")) {
      const clean = new URL(parsed.pathname, "https://www.reddit.com");
      return clean.toString();
    }
    return parsed.toString();
  }

  function resolveDouyinUrl(locationHref, itemId, isNote) {
    let parsed;
    try {
      parsed = new URL(locationHref);
    } catch {
      return locationHref;
    }
    if (itemId && /^\d+$/.test(String(itemId))) {
      return `https://www.douyin.com/${isNote ? "note" : "video"}/${itemId}`;
    }
    const modalId = parsed.searchParams.get("modal_id");
    if (modalId && /^\d+$/.test(modalId)) {
      return `https://www.douyin.com/${isNote ? "note" : "video"}/${modalId}`;
    }
    const pathMatch = parsed.pathname.match(/^\/(video|note)\/(\d+)/);
    if (pathMatch) {
      return `https://www.douyin.com/${pathMatch[1]}/${pathMatch[2]}`;
    }
    return parsed.toString();
  }

  function resolveBilibiliUrl(locationHref) {
    let parsed;
    try {
      parsed = new URL(locationHref);
    } catch {
      return locationHref;
    }
    const clean = new URL(parsed.pathname, parsed.origin);
    const page = parsed.searchParams.get("p");
    if (page && /^\d+$/.test(page)) {
      clean.searchParams.set("p", page);
    }
    return clean.toString();
  }

  function resolveXiaohongshuUrl(locationHref, candidateHref) {
    let parsed;
    try {
      parsed = new URL(candidateHref || locationHref, locationHref);
    } catch {
      return locationHref;
    }
    const clean = new URL(parsed.pathname, parsed.origin);
    for (const key of ["xsec_token", "xsec_source"]) {
      const value = parsed.searchParams.get(key);
      if (value) clean.searchParams.set(key, value);
    }
    return clean.toString();
  }

  function isDedicatedDetailPage(site, rawUrl) {
    let parsed;
    try {
      parsed = new URL(rawUrl);
    } catch {
      return false;
    }
    const path = parsed.pathname;
    switch (site) {
      case "youtube":
        return path === "/watch" || /^\/shorts\/[A-Za-z0-9_-]+/.test(path);
      case "instagram":
        return /^\/(?:[^/]+\/)?(p|reel|reels|tv)\/[A-Za-z0-9_-]+/.test(path);
      case "twitter":
        return /^\/(?:[A-Za-z0-9_]+|i\/web)\/status\/\d+/.test(path);
      case "reddit":
        return /\/comments\/[A-Za-z0-9]+/.test(path) || /\/s\/[A-Za-z0-9]+/.test(path);
      case "douyin":
        return /^\/(video|note)\/\d+/.test(path) || /^\d+$/.test(parsed.searchParams.get("modal_id") || "");
      case "bilibili":
        return /^\/video\/(BV|av)[A-Za-z0-9]+/i.test(path) || /^\/bangumi\/play\//.test(path);
      case "xiaohongshu":
        return /^\/(explore|discovery\/item)\/[A-Za-z0-9]+/.test(path);
      default:
        return false;
    }
  }

  function shouldShowFallbackButton({ site, href, hasMediaElement, inlineButtonCount, fallbackEnabled }) {
    if (site === "unsupported") return false;
    if (site === "fallback-known") return Boolean(fallbackEnabled);
    if (site === "generic") return Boolean(fallbackEnabled && hasMediaElement);
    // For dedicated sites, only show the floating button as an automatic safety net
    // if we are on a detail page and no inline button mounted.
    if (inlineButtonCount === 0 && isDedicatedDetailPage(site, href)) {
      return true;
    }
    return false;
  }

  function resolveCurrentPageUrl(site, href) {
    switch (site) {
      case "youtube":
        return resolveYouTubeUrl(href);
      case "instagram":
        return resolveInstagramUrl(href);
      case "twitter":
        return resolveTwitterUrl(href);
      case "reddit":
        return resolveRedditUrl(href);
      case "douyin":
        return resolveDouyinUrl(href);
      case "bilibili":
        return resolveBilibiliUrl(href);
      case "xiaohongshu":
        return resolveXiaohongshuUrl(href);
      default:
        return href;
    }
  }

  function getDownloadedMediaKey(rawUrl) {
    if (typeof rawUrl !== "string" || !rawUrl.trim()) return null;
    let parsed;
    try {
      parsed = new URL(rawUrl.trim());
    } catch {
      return null;
    }
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
      return null;
    }
    const host = parsed.hostname.toLowerCase();
    const path = parsed.pathname;

    if (matchesDomain(host, "youtube.com") || host === "youtu.be") {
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

    if (matchesDomain(host, "bilibili.com")) {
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

    if (matchesDomain(host, "instagram.com")) {
      const igMatch = path.match(/^\/(?:[^/]+\/)?(?:p|reel|reels|tv)\/([A-Za-z0-9_-]+)/);
      if (igMatch) {
        const imgIndex = parsed.searchParams.get("img_index");
        const idxSuffix = imgIndex && /^\d+$/.test(imgIndex) && Number(imgIndex) > 0 ? `:i${Number(imgIndex)}` : "";
        return `instagram:${igMatch[1]}${idxSuffix}`;
      }
    }

    if (matchesDomain(host, "x.com") || matchesDomain(host, "twitter.com")) {
      const twMatch = path.match(/^\/(?:[A-Za-z0-9_]+|i\/web)\/status\/(\d+)/);
      if (twMatch) {
        return `twitter:${twMatch[1]}`;
      }
    }

    if (matchesDomain(host, "reddit.com")) {
      const rdMatch = path.match(/\/comments\/([A-Za-z0-9]+)/);
      if (rdMatch) {
        return `reddit:${rdMatch[1].toLowerCase()}`;
      }
      const rdShare = path.match(/\/s\/([A-Za-z0-9]+)/);
      if (rdShare) {
        return `reddit:s:${rdShare[1]}`;
      }
    }

    if (matchesDomain(host, "douyin.com") || matchesDomain(host, "iesdouyin.com")) {
      const modalId = parsed.searchParams.get("modal_id");
      if (modalId && /^\d+$/.test(modalId)) {
        return `douyin:${modalId}`;
      }
      const dyMatch = path.match(/^\/(?:video|note)\/(\d+)/);
      if (dyMatch) {
        return `douyin:${dyMatch[1]}`;
      }
    }

    if (matchesDomain(host, "xiaohongshu.com")) {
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

  root.SuperDownloaderAdapters = {
    detectSite,
    resolveYouTubeUrl,
    resolveInstagramUrl,
    resolveTwitterUrl,
    parseTwitterStatusUrl,
    normalizeTwitterImageUrl,
    normalizeTwitterGifUrl,
    buildTwitterDirectFilename,
    resolveRedditUrl,
    resolveDouyinUrl,
    resolveBilibiliUrl,
    resolveXiaohongshuUrl,
    resolveCurrentPageUrl,
    getDownloadedMediaKey,
    isDedicatedDetailPage,
    shouldShowFallbackButton,
  };
})(globalThis);
