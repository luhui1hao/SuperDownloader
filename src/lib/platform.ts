export interface PlatformInfo {
  id: string;
  name: string;
  color: string;
  icon: string;
}

const PLATFORMS: Record<string, PlatformInfo> = {
  youtube: { id: "youtube", name: "YouTube", color: "#FF0000", icon: "▶" },
  bilibili: { id: "bilibili", name: "哔哩哔哩", color: "#00A1D6", icon: "📺" },
  instagram: { id: "instagram", name: "Instagram", color: "#E4405F", icon: "📷" },
  twitter: { id: "twitter", name: "X / Twitter", color: "#000000", icon: "𝕏" },
  pornhub: { id: "pornhub", name: "Pornhub", color: "#FF9000", icon: "🔞" },
  tiktok: { id: "tiktok", name: "TikTok", color: "#000000", icon: "🎵" },
  weibo: { id: "weibo", name: "微博", color: "#E6162D", icon: "🔴" },
  douyin: { id: "douyin", name: "抖音", color: "#000000", icon: "🎶" },
  xiaohongshu: { id: "xiaohongshu", name: "小红书", color: "#FE2C55", icon: "📕" },
  zhihu: { id: "zhihu", name: "知乎", color: "#0066FF", icon: "知" },
  vimeo: { id: "vimeo", name: "Vimeo", color: "#1AB7EA", icon: "🎬" },
  facebook: { id: "facebook", name: "Facebook", color: "#1877F2", icon: "👤" },
  reddit: { id: "reddit", name: "Reddit", color: "#FF4500", icon: "🤖" },
  twitch: { id: "twitch", name: "Twitch", color: "#9146FF", icon: "🎮" },
  soundcloud: { id: "soundcloud", name: "SoundCloud", color: "#FF5500", icon: "☁" },
  generic: { id: "generic", name: "通用网站", color: "#6B7280", icon: "🌐" },
};

const URL_PATTERNS: Array<{ pattern: RegExp; platform: string }> = [
  { pattern: /youtube\.com|youtu\.be/i, platform: "youtube" },
  { pattern: /bilibili\.com|b23\.tv|bili/i, platform: "bilibili" },
  { pattern: /instagram\.com|instagr\.am/i, platform: "instagram" },
  { pattern: /twitter\.com|x\.com/i, platform: "twitter" },
  { pattern: /pornhub\.com|phncdn\.com/i, platform: "pornhub" },
  { pattern: /tiktok\.com/i, platform: "tiktok" },
  { pattern: /weibo\.com|weibo\.cn/i, platform: "weibo" },
  { pattern: /douyin\.com|iesdouyin\.com/i, platform: "douyin" },
  { pattern: /xiaohongshu\.com|xhslink\.(?:com|cn)/i, platform: "xiaohongshu" },
  { pattern: /zhihu\.com/i, platform: "zhihu" },
  { pattern: /vimeo\.com/i, platform: "vimeo" },
  { pattern: /facebook\.com|fb\.watch/i, platform: "facebook" },
  { pattern: /reddit\.com|redd\.it/i, platform: "reddit" },
  { pattern: /twitch\.tv/i, platform: "twitch" },
  { pattern: /soundcloud\.com/i, platform: "soundcloud" },
];

export function detectPlatform(url: string): PlatformInfo {
  for (const { pattern, platform } of URL_PATTERNS) {
    if (pattern.test(url)) {
      return PLATFORMS[platform];
    }
  }
  return PLATFORMS.generic;
}

export function isValidUrl(str: string): boolean {
  try {
    const url = new URL(str);
    return url.protocol === "http:" || url.protocol === "https:";
  } catch {
    return false;
  }
}

export function supportsChromeSessionBridge(value: string): boolean {
  try {
    const { hostname, protocol } = new URL(value);
    return (protocol === "http:" || protocol === "https:") && (
      hostname === "youtu.be" ||
      [
        "youtube.com",
        "instagram.com",
        "x.com",
        "twitter.com",
        "reddit.com",
        "bilibili.com",
        "b23.tv",
        "douyin.com",
        "iesdouyin.com",
        "xiaohongshu.com",
        "xhslink.com",
        "xhslink.cn",
      ].some((domain) => hostname === domain || hostname.endsWith(`.${domain}`))
    );
  } catch {
    return false;
  }
}

export function isDownloadSourceUrl(str: string): boolean {
  try {
    const url = new URL(str);
    if (url.protocol === "http:" || url.protocol === "https:") return true;
    return (
      url.protocol === "magnet:" &&
      url.searchParams.getAll("xt").some((value) => /^urn:btih:/i.test(value))
    );
  } catch {
    return false;
  }
}

export { PLATFORMS };
