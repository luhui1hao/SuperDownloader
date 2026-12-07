import { useDownloadStore } from "@/stores/downloadStore";

export type Locale = "zh-CN" | "en-US";

const LOCALE_STORAGE_KEY = "superdownloader.language";

const ZH_CN = {
  "nav.downloads": "下载",
  "nav.files": "文件",
  "nav.subscriptions": "订阅",
  "nav.history": "历史",
  "nav.settings": "设置",
  "footer.supported": "支持 YouTube、Bilibili、Instagram、X、TikTok 等 1800+ 网站",
  "url.placeholder": "粘贴视频/图片链接，支持 YouTube、B站、Instagram、X 等 1800+ 网站...",
  "url.batchImport": "批量导入多条链接或 .txt 清单",
  "url.paste": "从剪贴板粘贴",
  "url.parse": "解析链接",
  "url.clear": "清除内容",
  "tasks.title": "下载任务",
  "tasks.emptyTitle": "暂无下载任务",
  "tasks.emptySubtitle": "粘贴链接开始下载，支持多条链接批量导入或直接拖入 .txt 链接清单",
  "tasks.activeCount": "{count} 个进行中",
  "tasks.retryFailed": "重试失败 ({count})",
  "tasks.cancelAll": "全部取消",
  "files.newTitle": "新建文件 / BT 下载",
  "files.placeholder": "粘贴 HTTP/HTTPS 直链或 magnet 链接，或直接拖入 .torrent / .txt",
  "files.download": "下载",
  "files.listTitle": "文件与 BT 任务",
  "files.emptyTitle": "暂无文件任务",
  "files.pauseAll": "全部暂停",
  "files.resumeAll": "全部继续",
  "history.title": "下载历史",
  "history.emptyTitle": "暂无下载记录",
  "history.emptySubtitle": "完成、失败或取消的任务会显示在这里",
  "history.clear": "清空历史",
  "history.searchPlaceholder": "搜索标题、来源链接或保存路径",
  "subs.title": "频道与播放列表订阅",
  "subs.subtitle": "添加 YouTube 频道、播放列表或 B站合集，定时自动检查并入队新发布内容",
  "subs.urlPlaceholder": "粘贴频道主页或播放列表链接（如 https://www.youtube.com/@channel/videos）",
  "subs.add": "添加订阅",
  "subs.adding": "正在解析列表...",
  "subs.checkAll": "全部检查更新",
  "subs.checking": "检查中...",
  "subs.checkNow": "检查更新",
  "subs.emptyTitle": "暂无追更订阅",
  "subs.emptySubtitle": "添加你常看的创作者频道或播放列表，应用在后台常驻时会自动追踪新内容",
  "subs.interval": "检查频率",
  "subs.initial": "首次添加",
  "subs.initialTrackOnly": "仅追踪后续新发布",
  "subs.initialLatest1": "先下载最新 1 条",
  "subs.initialLatest3": "先下载最新 3 条",
  "subs.interval30": "每 30 分钟",
  "subs.interval60": "每小时",
  "subs.interval360": "每 6 小时",
  "subs.interval1440": "每天",
  "subs.interval0": "仅手动检查",
  "subs.lastChecked": "上次检查",
  "subs.neverChecked": "尚未检查",
  "subs.downloaded": "已自动下载 {count} 项",
  "subs.tracking": "追踪 {count} 条已知记录",
  "subs.removeTitle": "取消此订阅？",
  "subs.removeDesc": "将停止追踪「{title}」，已下载的本地文件不会受影响。",
  "subs.removeConfirm": "取消订阅",
  "diag.button": "诊断日志",
  "diag.title": "失败诊断日志（已自动脱敏）",
  "diag.copy": "复制诊断信息",
  "diag.copied": "已复制",
  "diag.loading": "正在生成诊断信息...",
  "clipboard.detected": "检测到剪贴板新链接",
  "clipboard.parse": "立即解析",
  "clipboard.downloadBt": "BT 下载",
  "clipboard.dismiss": "忽略",
  "drop.title": "松开以导入文件",
  "drop.subtitle": "支持 .torrent 种子文件与 .txt 批量链接清单",
  "settings.appearance": "外观与桌面",
  "settings.storage": "下载与存储",
  "settings.performance": "速度与并行",
  "settings.network": "网络与登录",
  "settings.updates": "引擎与更新",
  "settings.save": "保存设置",
  "settings.back": "返回",
} as const;

export type I18nKey = keyof typeof ZH_CN;

const EN_US: Record<I18nKey, string> = {
  "nav.downloads": "Downloads",
  "nav.files": "Files",
  "nav.subscriptions": "Subscriptions",
  "nav.history": "History",
  "nav.settings": "Settings",
  "footer.supported": "Supports YouTube, Bilibili, Instagram, X, TikTok & 1800+ sites",
  "url.placeholder": "Paste a video or image URL from YouTube, Bilibili, Instagram, X, and 1800+ sites...",
  "url.batchImport": "Batch import multiple URLs or a .txt list",
  "url.paste": "Paste from clipboard",
  "url.parse": "Parse URL",
  "url.clear": "Clear input",
  "tasks.title": "Download Tasks",
  "tasks.emptyTitle": "No download tasks yet",
  "tasks.emptySubtitle": "Paste a URL to start, batch-import multiple links, or drop a .txt URL list",
  "tasks.activeCount": "{count} active",
  "tasks.retryFailed": "Retry Failed ({count})",
  "tasks.cancelAll": "Cancel All",
  "files.newTitle": "New File / BitTorrent Download",
  "files.placeholder": "Paste an HTTP/HTTPS URL or magnet link, or drop a .torrent / .txt file",
  "files.download": "Download",
  "files.listTitle": "File & BitTorrent Tasks",
  "files.emptyTitle": "No file tasks yet",
  "files.pauseAll": "Pause All",
  "files.resumeAll": "Resume All",
  "history.title": "Download History",
  "history.emptyTitle": "No download history yet",
  "history.emptySubtitle": "Completed, failed, and cancelled tasks appear here",
  "history.clear": "Clear History",
  "history.searchPlaceholder": "Search title, source URL, or file path",
  "subs.title": "Channel & Playlist Subscriptions",
  "subs.subtitle": "Track YouTube channels, playlists, or Bilibili collections and auto-queue new uploads",
  "subs.urlPlaceholder": "Paste a channel or playlist URL (e.g. https://www.youtube.com/@channel/videos)",
  "subs.add": "Subscribe",
  "subs.adding": "Checking feed...",
  "subs.checkAll": "Check All Now",
  "subs.checking": "Checking...",
  "subs.checkNow": "Check Now",
  "subs.emptyTitle": "No subscriptions yet",
  "subs.emptySubtitle": "Add your favorite channels or playlists to automatically queue new videos in the background",
  "subs.interval": "Interval",
  "subs.initial": "On subscribe",
  "subs.initialTrackOnly": "Track future uploads only",
  "subs.initialLatest1": "Download latest 1 item",
  "subs.initialLatest3": "Download latest 3 items",
  "subs.interval30": "Every 30 min",
  "subs.interval60": "Hourly",
  "subs.interval360": "Every 6 hours",
  "subs.interval1440": "Daily",
  "subs.interval0": "Manual only",
  "subs.lastChecked": "Last checked",
  "subs.neverChecked": "Never checked",
  "subs.downloaded": "{count} auto-downloaded",
  "subs.tracking": "{count} tracked items",
  "subs.removeTitle": "Remove subscription?",
  "subs.removeDesc": "Stop tracking \"{title}\". Already downloaded files will not be deleted.",
  "subs.removeConfirm": "Unsubscribe",
  "diag.button": "Diagnostics",
  "diag.title": "Failure Diagnostics (Sanitized)",
  "diag.copy": "Copy Diagnostics",
  "diag.copied": "Copied",
  "diag.loading": "Collecting diagnostics...",
  "clipboard.detected": "New link detected in clipboard",
  "clipboard.parse": "Parse Now",
  "clipboard.downloadBt": "Download BT",
  "clipboard.dismiss": "Dismiss",
  "drop.title": "Drop files to import",
  "drop.subtitle": "Supports .torrent files and .txt URL lists",
  "settings.appearance": "Appearance & Desktop",
  "settings.storage": "Downloads & Storage",
  "settings.performance": "Speed & Concurrency",
  "settings.network": "Network & Login",
  "settings.updates": "Engine & Updates",
  "settings.save": "Save Changes",
  "settings.back": "Back",
};

const DICTIONARIES: Record<Locale, Record<I18nKey, string>> = {
  "zh-CN": ZH_CN,
  "en-US": EN_US,
};

export function normalizeLocale(raw?: string | null): Locale {
  return raw === "en-US" ? "en-US" : "zh-CN";
}

export function readCachedLocale(): Locale {
  try {
    return normalizeLocale(window.localStorage.getItem(LOCALE_STORAGE_KEY));
  } catch {
    return "zh-CN";
  }
}

export function cacheLocale(locale: Locale): void {
  try {
    window.localStorage.setItem(LOCALE_STORAGE_KEY, locale);
  } catch {
    // Ignore storage errors in restricted environments.
  }
}

export function translate(
  locale: Locale,
  key: I18nKey,
  params?: Record<string, string | number>
): string {
  const template = DICTIONARIES[locale]?.[key] ?? ZH_CN[key];
  if (!params) return template;
  return template.replace(/\{(\w+)\}/g, (_, token: string) =>
    token in params ? String(params[token]) : `{${token}}`
  );
}

export function useT() {
  const rawLang = useDownloadStore((state) => state.config?.language);
  const locale = rawLang ? normalizeLocale(rawLang) : readCachedLocale();
  return {
    locale,
    t: (key: I18nKey, params?: Record<string, string | number>) =>
      translate(locale, key, params),
  };
}
