import type { AppConfig } from "@/stores/downloadStore";

export type SettingsCategoryId =
  | "appearance"
  | "storage"
  | "performance"
  | "network"
  | "sync"
  | "updates";

export const MIN_CONCURRENT_DOWNLOADS = 1;
export const MAX_CONCURRENT_DOWNLOADS = 10;
export const MIN_FILE_CONNECTIONS = 1;
export const MAX_FILE_CONNECTIONS = 16;
export const MIN_VIDEO_FRAGMENTS = 1;
export const MAX_VIDEO_FRAGMENTS = 32;
export const MIN_SPEED_LIMIT_KBPS = 0;
export const MAX_SPEED_LIMIT_KBPS = 1_000_000;

export const DEFAULT_APP_CONFIG: AppConfig = {
  download_path: "",
  max_concurrent: 3,
  file_download_concurrency: 4,
  video_fragment_concurrency: 1,
  default_format: "best",
  filename_template: "%(title)s.%(ext)s",
  proxy: "",
  proxy_rules: [],
  preferred_browser: "",
  auto_update_ytdlp: true,
  speed_limit_kbps: 0,
  organize_mode: "",
  theme: "system",
  close_to_tray: true,
  notify_on_complete: true,
  language: "zh-CN",
  clipboard_watch: false,
  torrent_engine_preference: "auto",
  max_auto_retries: 0,
  post_queue_action: "",
  schedule_enabled: false,
  schedule_start_hour: 0,
  schedule_end_hour: 7,
  local_api_enabled: false,
  local_api_port: 17890,
  local_api_token: "",
  webhook_url: "",
};

export interface SettingsDraft {
  config: AppConfig;
  maxConcurrentText: string;
  fileConcurrencyText: string;
  fragmentConcurrencyText: string;
  speedLimitText: string;
}

export interface SettingsValidationErrors {
  download_path?: string;
  filename_template?: string;
  max_concurrent?: string;
  file_download_concurrency?: string;
  video_fragment_concurrency?: string;
  speed_limit_kbps?: string;
}

export const THEME_OPTIONS = [
  {
    value: "system",
    label: "跟随系统",
    description: "自动同步操作系统的浅色与深色外观",
  },
  {
    value: "light",
    label: "浅色模式",
    description: "温和纸感浅色界面，日间阅读更舒适",
  },
  {
    value: "dark",
    label: "深色模式",
    description: "低眩光暖调深色界面，夜间使用更护眼",
  },
] as const;

export const LANGUAGE_OPTIONS = [
  {
    value: "zh-CN",
    label: "简体中文",
    description: "默认中文界面",
  },
  {
    value: "en-US",
    label: "English",
    description: "English interface",
  },
] as const;

export const TORRENT_ENGINE_OPTIONS = [
  {
    value: "auto",
    label: "自动选择",
    description: "优先协同 qBittorrent，未安装时自动切换内置 aria2 引擎",
  },
  {
    value: "aria2",
    label: "优先内置 aria2",
    description: "无需安装外部客户端，直接使用内置轻量化 BT 引擎",
  },
  {
    value: "qbittorrent",
    label: "优先 qBittorrent",
    description: "优先调用本地 qBittorrent 进行高连接数做种与下载",
  },
] as const;

export const ORGANIZE_MODE_OPTIONS = [
  {
    value: "",
    label: "不自动分类",
    description: "全部文件直接保存到默认下载目录",
  },
  {
    value: "site",
    label: "按平台分类",
    description: "自动创建 YouTube、Bilibili、X、小红书等子目录",
  },
  {
    value: "site_uploader",
    label: "按平台与作者分类",
    description: "按「平台 / 创作者」二级目录自动整理作品",
  },
  {
    value: "date",
    label: "按年月分类",
    description: "按当前月份（如 2026-12）归档下载文件",
  },
] as const;

export const SPEED_LIMIT_PRESETS = [
  { value: 0, label: "不限速" },
  { value: 2048, label: "2 MB/s" },
  { value: 5120, label: "5 MB/s" },
  { value: 10240, label: "10 MB/s" },
  { value: 20480, label: "20 MB/s" },
] as const;

export const FORMAT_OPTIONS = [
  {
    value: "best",
    label: "最佳质量",
    description: "自动匹配最高可用的画质与音质",
  },
  {
    value: "bestvideo+bestaudio",
    label: "最佳视频 + 音频",
    description: "分别下载最高视频与音轨后合并",
  },
  {
    value: "bestaudio",
    label: "仅音频",
    description: "只提取音轨，适合音乐或播客",
  },
  {
    value: "worst",
    label: "最小文件",
    description: "优先节省存储空间与网络流量",
  },
] as const;

export const BROWSER_OPTIONS = [
  { value: "", label: "需要时询问" },
  { value: "chrome", label: "Chrome" },
  { value: "edge", label: "Edge" },
  { value: "firefox", label: "Firefox" },
] as const;

export const TEMPLATE_VARIABLES = [
  { token: "%(title)s", label: "标题" },
  { token: "%(ext)s", label: "扩展名" },
  { token: "%(uploader)s", label: "作者" },
  { token: "%(id)s", label: "视频 ID" },
] as const;

export const FILE_CONNECTION_PRESETS = [1, 4, 8, 16] as const;
export const FRAGMENT_PRESETS = [1, 4, 8, 16] as const;

export function createSettingsDraft(config: AppConfig | null): SettingsDraft {
  const base = config ?? DEFAULT_APP_CONFIG;
  return {
    config: {
      ...base,
      speed_limit_kbps: base.speed_limit_kbps ?? 0,
      organize_mode: base.organize_mode === "none" ? "" : (base.organize_mode ?? ""),
      theme: base.theme ?? "system",
      close_to_tray: base.close_to_tray ?? true,
      notify_on_complete: base.notify_on_complete ?? true,
      language: base.language ?? "zh-CN",
      clipboard_watch: base.clipboard_watch ?? false,
      torrent_engine_preference: base.torrent_engine_preference ?? "auto",
      proxy_rules: base.proxy_rules ?? [],
      max_auto_retries: base.max_auto_retries ?? 0,
      post_queue_action: base.post_queue_action ?? "",
      schedule_enabled: base.schedule_enabled ?? false,
      schedule_start_hour: base.schedule_start_hour ?? 0,
      schedule_end_hour: base.schedule_end_hour ?? 7,
      local_api_enabled: base.local_api_enabled ?? false,
      local_api_port: base.local_api_port ?? 17890,
      local_api_token: base.local_api_token ?? "",
      webhook_url: base.webhook_url ?? "",
    },
    maxConcurrentText: String(base.max_concurrent),
    fileConcurrencyText: String(
      base.file_download_concurrency ?? DEFAULT_APP_CONFIG.file_download_concurrency
    ),
    fragmentConcurrencyText: String(
      base.video_fragment_concurrency ?? DEFAULT_APP_CONFIG.video_fragment_concurrency
    ),
    speedLimitText: String(base.speed_limit_kbps ?? 0),
  };
}

function parseStrictInteger(raw: string): number | null {
  const trimmed = raw.trim();
  if (!/^\d+$/.test(trimmed)) return null;
  const parsed = Number(trimmed);
  return Number.isSafeInteger(parsed) ? parsed : null;
}

export function validateSettingsDraft(draft: SettingsDraft): {
  errors: SettingsValidationErrors;
  resolvedConfig: AppConfig | null;
} {
  const errors: SettingsValidationErrors = {};

  if (!draft.config.download_path.trim()) {
    errors.download_path = "下载目录不能为空。";
  }

  if (!draft.config.filename_template.trim()) {
    errors.filename_template = "文件名模板不能为空。";
  }

  const maxConcurrent = parseStrictInteger(draft.maxConcurrentText);
  if (
    maxConcurrent === null ||
    maxConcurrent < MIN_CONCURRENT_DOWNLOADS ||
    maxConcurrent > MAX_CONCURRENT_DOWNLOADS
  ) {
    errors.max_concurrent = `请输入 ${MIN_CONCURRENT_DOWNLOADS} 到 ${MAX_CONCURRENT_DOWNLOADS} 之间的整数。`;
  }

  const fileConcurrency = parseStrictInteger(draft.fileConcurrencyText);
  if (
    fileConcurrency === null ||
    fileConcurrency < MIN_FILE_CONNECTIONS ||
    fileConcurrency > MAX_FILE_CONNECTIONS
  ) {
    errors.file_download_concurrency = `请输入 ${MIN_FILE_CONNECTIONS} 到 ${MAX_FILE_CONNECTIONS} 之间的整数。`;
  }

  const fragmentConcurrency = parseStrictInteger(draft.fragmentConcurrencyText);
  if (
    fragmentConcurrency === null ||
    fragmentConcurrency < MIN_VIDEO_FRAGMENTS ||
    fragmentConcurrency > MAX_VIDEO_FRAGMENTS
  ) {
    errors.video_fragment_concurrency = `请输入 ${MIN_VIDEO_FRAGMENTS} 到 ${MAX_VIDEO_FRAGMENTS} 之间的整数。`;
  }

  const speedLimit = parseStrictInteger(draft.speedLimitText);
  if (
    speedLimit === null ||
    speedLimit < MIN_SPEED_LIMIT_KBPS ||
    speedLimit > MAX_SPEED_LIMIT_KBPS
  ) {
    errors.speed_limit_kbps = `请输入 ${MIN_SPEED_LIMIT_KBPS} 到 ${MAX_SPEED_LIMIT_KBPS} 之间的整数（KB/s），0 表示不限速。`;
  }

  if (
    Object.keys(errors).length > 0 ||
    maxConcurrent === null ||
    fileConcurrency === null ||
    fragmentConcurrency === null ||
    speedLimit === null
  ) {
    return { errors, resolvedConfig: null };
  }

  return {
    errors,
    resolvedConfig: {
      ...draft.config,
      download_path: draft.config.download_path.trim(),
      filename_template: draft.config.filename_template.trim(),
      proxy: draft.config.proxy.trim(),
      max_concurrent: maxConcurrent,
      file_download_concurrency: fileConcurrency,
      video_fragment_concurrency: fragmentConcurrency,
      speed_limit_kbps: speedLimit,
      organize_mode: draft.config.organize_mode === "none" ? "" : (draft.config.organize_mode ?? ""),
      theme: draft.config.theme ?? "system",
      close_to_tray: draft.config.close_to_tray ?? true,
      notify_on_complete: draft.config.notify_on_complete ?? true,
      language: draft.config.language ?? "zh-CN",
      clipboard_watch: draft.config.clipboard_watch ?? false,
      torrent_engine_preference: draft.config.torrent_engine_preference ?? "auto",
      proxy_rules: draft.config.proxy_rules ?? [],
      max_auto_retries: Math.min(5, Math.max(0, draft.config.max_auto_retries ?? 0)),
      post_queue_action: draft.config.post_queue_action ?? "",
      schedule_enabled: Boolean(draft.config.schedule_enabled),
      schedule_start_hour: Math.min(23, Math.max(0, draft.config.schedule_start_hour ?? 0)),
      schedule_end_hour: Math.min(23, Math.max(0, draft.config.schedule_end_hour ?? 7)),
      local_api_enabled: Boolean(draft.config.local_api_enabled),
      local_api_port: Math.max(1024, draft.config.local_api_port ?? 17890),
      local_api_token: (draft.config.local_api_token ?? "").trim(),
      webhook_url: (draft.config.webhook_url ?? "").trim(),
    },
  };
}

export function getDirtyCategories(
  draft: SettingsDraft,
  savedConfig: AppConfig | null
): Set<SettingsCategoryId> {
  const base = savedConfig ?? DEFAULT_APP_CONFIG;
  const dirty = new Set<SettingsCategoryId>();
  const baseOrganize = base.organize_mode === "none" ? "" : (base.organize_mode ?? "");
  const draftOrganize =
    draft.config.organize_mode === "none" ? "" : (draft.config.organize_mode ?? "");

  if (
    (draft.config.theme ?? "system") !== (base.theme ?? "system") ||
    (draft.config.close_to_tray ?? true) !== (base.close_to_tray ?? true) ||
    (draft.config.notify_on_complete ?? true) !== (base.notify_on_complete ?? true) ||
    (draft.config.language ?? "zh-CN") !== (base.language ?? "zh-CN") ||
    (draft.config.clipboard_watch ?? false) !== (base.clipboard_watch ?? false)
  ) {
    dirty.add("appearance");
  }

  if (
    draft.config.download_path !== base.download_path ||
    draft.config.filename_template !== base.filename_template ||
    draft.config.default_format !== base.default_format ||
    draftOrganize !== baseOrganize ||
    (draft.config.torrent_engine_preference ?? "auto") !==
      (base.torrent_engine_preference ?? "auto")
  ) {
    dirty.add("storage");
  }

  if (
    draft.maxConcurrentText.trim() !== String(base.max_concurrent) ||
    draft.fileConcurrencyText.trim() !==
      String(base.file_download_concurrency ?? DEFAULT_APP_CONFIG.file_download_concurrency) ||
    draft.fragmentConcurrencyText.trim() !==
      String(base.video_fragment_concurrency ?? DEFAULT_APP_CONFIG.video_fragment_concurrency) ||
    draft.speedLimitText.trim() !== String(base.speed_limit_kbps ?? 0) ||
    (draft.config.max_auto_retries ?? 0) !== (base.max_auto_retries ?? 0) ||
    (draft.config.post_queue_action ?? "") !== (base.post_queue_action ?? "") ||
    Boolean(draft.config.schedule_enabled) !== Boolean(base.schedule_enabled) ||
    (draft.config.schedule_start_hour ?? 0) !== (base.schedule_start_hour ?? 0) ||
    (draft.config.schedule_end_hour ?? 7) !== (base.schedule_end_hour ?? 7)
  ) {
    dirty.add("performance");
  }

  if (
    draft.config.proxy !== base.proxy ||
    draft.config.preferred_browser !== base.preferred_browser ||
    JSON.stringify(draft.config.proxy_rules ?? []) !== JSON.stringify(base.proxy_rules ?? [])
  ) {
    dirty.add("network");
  }

  if (
    Boolean(draft.config.local_api_enabled) !== Boolean(base.local_api_enabled) ||
    (draft.config.local_api_port ?? 17890) !== (base.local_api_port ?? 17890) ||
    (draft.config.local_api_token ?? "") !== (base.local_api_token ?? "") ||
    (draft.config.webhook_url ?? "") !== (base.webhook_url ?? "")
  ) {
    dirty.add("sync");
  }

  if (draft.config.auto_update_ytdlp !== base.auto_update_ytdlp) {
    dirty.add("updates");
  }

  return dirty;
}

export function getErrorCategories(
  errors: SettingsValidationErrors
): Set<SettingsCategoryId> {
  const categories = new Set<SettingsCategoryId>();
  if (errors.download_path || errors.filename_template) {
    categories.add("storage");
  }
  if (
    errors.max_concurrent ||
    errors.file_download_concurrency ||
    errors.video_fragment_concurrency ||
    errors.speed_limit_kbps
  ) {
    categories.add("performance");
  }
  return categories;
}

export function getFirstErrorField(
  errors: SettingsValidationErrors
): { category: SettingsCategoryId; field: keyof SettingsValidationErrors } | null {
  if (errors.download_path) return { category: "storage", field: "download_path" };
  if (errors.filename_template) return { category: "storage", field: "filename_template" };
  if (errors.max_concurrent) return { category: "performance", field: "max_concurrent" };
  if (errors.file_download_concurrency) {
    return { category: "performance", field: "file_download_concurrency" };
  }
  if (errors.video_fragment_concurrency) {
    return { category: "performance", field: "video_fragment_concurrency" };
  }
  if (errors.speed_limit_kbps) {
    return { category: "performance", field: "speed_limit_kbps" };
  }
  return null;
}

export function previewFilenameTemplate(template: string): string {
  const trimmed = template.trim();
  if (!trimmed) return "未填写模板";
  return trimmed
    .replace(/%\(title\)s/g, "示例视频")
    .replace(/%\(ext\)s/g, "mp4")
    .replace(/%\(uploader\)s/g, "创作者")
    .replace(/%\(id\)s/g, "dQw4w9WgXcQ");
}

export function insertTemplateVariable(template: string, token: string): string {
  if (!template) return token;
  if (token === "%(ext)s") {
    return template.endsWith(".") ? `${template}${token}` : `${template}.${token}`;
  }
  const extIndex = template.lastIndexOf(".%(ext)s");
  if (extIndex > 0) {
    const prefix = template.slice(0, extIndex);
    const suffix = template.slice(extIndex);
    const separator = prefix.endsWith("-") || prefix.endsWith("_") || prefix.endsWith(" ") ? "" : " - ";
    return `${prefix}${separator}${token}${suffix}`;
  }
  const separator = template.endsWith("-") || template.endsWith("_") || template.endsWith(" ") ? "" : " - ";
  return `${template}${separator}${token}`;
}

export interface EngineUpdateStatus {
  kind: "success" | "error";
  title: string;
  detail?: string;
}

const YTDLP_VERSION_PATTERN = /(?:[a-z]+@)?(\d{4}\.\d{1,2}\.\d{1,2}(?:\.\d+)?)/i;

function extractVersionAfter(raw: string, pattern: RegExp): string | null {
  const match = raw.match(pattern);
  return match?.[1] ?? null;
}

export function formatEngineUpdateSuccess(raw: string): EngineUpdateStatus {
  const trimmed = raw.trim();
  if (!trimmed) {
    return {
      kind: "success",
      title: "下载引擎检查完成",
    };
  }

  if (/up to date/i.test(trimmed)) {
    const version =
      extractVersionAfter(
        trimmed,
        /up to date\s*\((?:[a-z]+@)?(\d{4}\.\d{1,2}\.\d{1,2}(?:\.\d+)?)/i
      ) ??
      extractVersionAfter(
        trimmed,
        /Latest version:\s*(?:[a-z]+@)?(\d{4}\.\d{1,2}\.\d{1,2}(?:\.\d+)?)/i
      ) ??
      extractVersionAfter(trimmed, YTDLP_VERSION_PATTERN);

    return {
      kind: "success",
      title: version
        ? `当前已是最新版本（${version}）`
        : "当前已是最新版本",
    };
  }

  if (/Updated yt-dlp to/i.test(trimmed)) {
    const previousVersion = extractVersionAfter(
      trimmed,
      /Current version:\s*(?:[a-z]+@)?(\d{4}\.\d{1,2}\.\d{1,2}(?:\.\d+)?)/i
    );
    const updatedVersion =
      extractVersionAfter(
        trimmed,
        /Updated yt-dlp to\s*(?:[a-z]+@)?(\d{4}\.\d{1,2}\.\d{1,2}(?:\.\d+)?)/i
      ) ??
      extractVersionAfter(
        trimmed,
        /Latest version:\s*(?:[a-z]+@)?(\d{4}\.\d{1,2}\.\d{1,2}(?:\.\d+)?)/i
      );

    if (previousVersion && updatedVersion && previousVersion !== updatedVersion) {
      return {
        kind: "success",
        title: `下载引擎已更新（${previousVersion} → ${updatedVersion}）`,
      };
    }

    return {
      kind: "success",
      title: updatedVersion
        ? `下载引擎已更新至 ${updatedVersion}`
        : "下载引擎已更新至最新版本",
    };
  }

  if (/^\d{4}\.\d{1,2}\.\d{1,2}(?:\.\d+)?$/.test(trimmed)) {
    return {
      kind: "success",
      title: `下载引擎已就绪（当前版本 ${trimmed}）`,
    };
  }

  return {
    kind: "success",
    title: "下载引擎检查完成",
    detail: trimmed,
  };
}

export function formatEngineUpdateError(error: unknown): EngineUpdateStatus {
  const raw = (error instanceof Error ? error.message : String(error)).trim();
  const cleaned = raw.replace(/^ERROR:\s*/i, "").trim();

  if (!cleaned) {
    return {
      kind: "error",
      title: "引擎更新失败，请稍后重试",
    };
  }

  if (/installed yt-dlp with pip|wheel from PyPi/i.test(cleaned)) {
    return {
      kind: "error",
      title: "当前使用的 yt-dlp 由系统包管理器安装，不支持应用内自更新",
      detail: "请通过 Homebrew / pip 更新，或重新安装包含内置引擎的完整版应用。",
    };
  }

  if (
    /Unable to obtain version info|URLError|timed out|ProxyError|Connection refused|Failed to establish a new connection|Could not resolve/i.test(
      cleaned
    )
  ) {
    return {
      kind: "error",
      title: "引擎更新失败：无法连接更新服务器",
      detail: `请检查网络连接或代理设置。(${cleaned})`,
    };
  }

  if (/[\u4e00-\u9fff]/.test(cleaned)) {
    return {
      kind: "error",
      title: "引擎更新失败",
      detail: cleaned,
    };
  }

  return {
    kind: "error",
    title: "引擎更新失败",
    detail: cleaned,
  };
}
