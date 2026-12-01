import type { AppConfig } from "@/stores/downloadStore";

export type SettingsCategoryId = "storage" | "performance" | "network" | "updates";

export const MIN_CONCURRENT_DOWNLOADS = 1;
export const MAX_CONCURRENT_DOWNLOADS = 10;
export const MIN_FILE_CONNECTIONS = 1;
export const MAX_FILE_CONNECTIONS = 16;
export const MIN_VIDEO_FRAGMENTS = 1;
export const MAX_VIDEO_FRAGMENTS = 32;

export const DEFAULT_APP_CONFIG: AppConfig = {
  download_path: "",
  max_concurrent: 3,
  file_download_concurrency: 4,
  video_fragment_concurrency: 1,
  default_format: "best",
  filename_template: "%(title)s.%(ext)s",
  proxy: "",
  preferred_browser: "",
  auto_update_ytdlp: true,
};

export interface SettingsDraft {
  config: AppConfig;
  maxConcurrentText: string;
  fileConcurrencyText: string;
  fragmentConcurrencyText: string;
}

export interface SettingsValidationErrors {
  download_path?: string;
  filename_template?: string;
  max_concurrent?: string;
  file_download_concurrency?: string;
  video_fragment_concurrency?: string;
}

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
    config: { ...base },
    maxConcurrentText: String(base.max_concurrent),
    fileConcurrencyText: String(
      base.file_download_concurrency ?? DEFAULT_APP_CONFIG.file_download_concurrency
    ),
    fragmentConcurrencyText: String(
      base.video_fragment_concurrency ?? DEFAULT_APP_CONFIG.video_fragment_concurrency
    ),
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

  if (
    Object.keys(errors).length > 0 ||
    maxConcurrent === null ||
    fileConcurrency === null ||
    fragmentConcurrency === null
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
    },
  };
}

export function getDirtyCategories(
  draft: SettingsDraft,
  savedConfig: AppConfig | null
): Set<SettingsCategoryId> {
  const base = savedConfig ?? DEFAULT_APP_CONFIG;
  const dirty = new Set<SettingsCategoryId>();

  if (
    draft.config.download_path !== base.download_path ||
    draft.config.filename_template !== base.filename_template ||
    draft.config.default_format !== base.default_format
  ) {
    dirty.add("storage");
  }

  if (
    draft.maxConcurrentText.trim() !== String(base.max_concurrent) ||
    draft.fileConcurrencyText.trim() !==
      String(base.file_download_concurrency ?? DEFAULT_APP_CONFIG.file_download_concurrency) ||
    draft.fragmentConcurrencyText.trim() !==
      String(base.video_fragment_concurrency ?? DEFAULT_APP_CONFIG.video_fragment_concurrency)
  ) {
    dirty.add("performance");
  }

  if (
    draft.config.proxy !== base.proxy ||
    draft.config.preferred_browser !== base.preferred_browser
  ) {
    dirty.add("network");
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
    errors.video_fragment_concurrency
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
