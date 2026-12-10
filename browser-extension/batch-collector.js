(function initBatchCollector(root) {
  const POST_LINK_PATTERNS = [
    { platform: "bilibili", re: /^https?:\/\/(?:www\.|m\.)?bilibili\.com\/video\/(?:BV[0-9A-Za-z]+|av\d+)/i },
    { platform: "youtube", re: /^https?:\/\/(?:www\.|m\.)?youtube\.com\/(?:watch\?v=|shorts\/)[A-Za-z0-9_-]{11}/i },
    { platform: "instagram", re: /^https?:\/\/(?:www\.)?instagram\.com\/(?:p|reel|reels|tv)\/[A-Za-z0-9_-]+/i },
    { platform: "twitter", re: /^https?:\/\/(?:www\.|mobile\.)?(?:x|twitter)\.com\/[^/]+\/status\/\d+/i },
    { platform: "xiaohongshu", re: /^https?:\/\/(?:www\.)?xiaohongshu\.com\/(?:explore|discovery\/item)\/[0-9a-f]+/i },
    { platform: "douyin", re: /^https?:\/\/(?:www\.)?douyin\.com\/(?:video|note)\/\d+/i },
    { platform: "threads", re: /^https?:\/\/(?:www\.)?threads\.(?:net|com)\/@[^/]+\/post\/[A-Za-z0-9_-]+/i },
    { platform: "weibo", re: /^https?:\/\/(?:www\.|m\.)?weibo\.(?:com|cn)\/(?:detail|status|\d+)\/[A-Za-z0-9]+/i },
    { platform: "tiktok", re: /^https?:\/\/(?:www\.|m\.)?tiktok\.com\/@[^/]+\/(?:video|photo)\/\d+/i },
    { platform: "pinterest", re: /^https?:\/\/(?:www\.)?pinterest\.[a-z.]+\/pin\/\d+/i },
  ];

  function upgradeImageUrl(raw) {
    if (!raw || typeof raw !== "string") return "";
    const trimmed = raw.trim();
    if (!trimmed.startsWith("http://") && !trimmed.startsWith("https://")) {
      return "";
    }
    try {
      const parsed = new URL(trimmed);
      const host = parsed.hostname.toLowerCase();
      if (host === "pbs.twimg.com" && parsed.pathname.startsWith("/media/")) {
        parsed.searchParams.set("name", "orig");
        return parsed.toString();
      }
      if (host.endsWith("pinimg.com")) {
        return trimmed.replace(/\/(?:236x|474x|564x|736x|1200x)\//, "/originals/");
      }
      return parsed.toString();
    } catch {
      return "";
    }
  }

  function classifyPostLink(href) {
    if (!href || typeof href !== "string") return null;
    for (const entry of POST_LINK_PATTERNS) {
      if (entry.re.test(href)) {
        return entry.platform;
      }
    }
    return null;
  }

  function normalizeLinkUrl(raw, baseUrl) {
    if (!raw || typeof raw !== "string") return "";
    try {
      const resolved = new URL(raw, baseUrl || "https://example.com");
      if (resolved.protocol !== "http:" && resolved.protocol !== "https:") {
        return "";
      }
      resolved.hash = "";
      return resolved.toString();
    } catch {
      return "";
    }
  }

  /**
   * Scans a DOM-like document for downloadable videos, high-res images, and platform post links.
   */
  function collectPageMediaItems(doc, pageUrl, options = {}) {
    const minImageDimension = Number(options.minImageDimension ?? 180);
    const items = [];
    const seen = new Set();

    const pushUnique = (item) => {
      if (!item.url || seen.has(item.url)) return;
      seen.add(item.url);
      items.push(item);
    };

    // 1. Direct <video> elements
    const videos = Array.from(doc.querySelectorAll ? doc.querySelectorAll("video") : []);
    for (const video of videos) {
      const sources = [];
      if (video.currentSrc) sources.push(video.currentSrc);
      if (video.src) sources.push(video.src);
      if (video.querySelectorAll) {
        for (const s of video.querySelectorAll("source")) {
          if (s.src) sources.push(s.src);
        }
      }
      for (const src of sources) {
        const normalized = normalizeLinkUrl(src, pageUrl);
        if (!normalized || normalized.startsWith("blob:")) continue;
        pushUnique({
          kind: "video",
          url: normalized,
          title: video.title || video.getAttribute?.("aria-label") || "页面视频",
          thumb: normalizeLinkUrl(video.poster || "", pageUrl) || "",
        });
      }
    }

    // 2. High-res <img> elements
    const imgs = Array.from(doc.querySelectorAll ? doc.querySelectorAll("img") : []);
    for (const img of imgs) {
      const rawSrc = img.currentSrc || img.src || img.getAttribute?.("data-src") || "";
      const resolved = normalizeLinkUrl(rawSrc, pageUrl);
      const upgraded = upgradeImageUrl(resolved);
      if (!upgraded || upgraded.endsWith(".svg") || upgraded.includes("emoji")) continue;
      const w = Number(img.naturalWidth || img.width || 0);
      const h = Number(img.naturalHeight || img.height || 0);
      if ((w > 0 && w < minImageDimension) || (h > 0 && h < minImageDimension)) {
        continue;
      }
      pushUnique({
        kind: "image",
        url: upgraded,
        title: (img.alt || "").trim() || `图片 ${w > 0 && h > 0 ? `${w}x${h}` : ""}`.trim(),
        thumb: upgraded,
        width: w || undefined,
        height: h || undefined,
      });
    }

    // 3. Platform post links (useful on profile/feed/collection pages)
    const links = Array.from(doc.querySelectorAll ? doc.querySelectorAll("a[href]") : []);
    for (const a of links) {
      const href = normalizeLinkUrl(a.getAttribute?.("href") || a.href || "", pageUrl);
      const platform = classifyPostLink(href);
      if (!platform) continue;
      const label =
        (a.getAttribute?.("title") || a.textContent || "").trim().replace(/\s+/g, " ").slice(0, 64) ||
        `${platform} 帖子`;
      pushUnique({
        kind: "post",
        platform,
        url: href,
        title: label,
        thumb: "",
      });
    }

    return items;
  }

  const api = {
    collectPageMediaItems,
    upgradeImageUrl,
    classifyPostLink,
  };

  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  }
  if (root) {
    root.SdBatchCollector = api;
  }
})(typeof globalThis !== "undefined" ? globalThis : this);
