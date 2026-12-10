import { create } from "zustand";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { check, type DownloadEvent } from "@tauri-apps/plugin-updater";
import { isTerminalTask } from "@/lib/taskFilters";
import { supportsChromeSessionBridge } from "@/lib/platform";
import { DEFAULT_MEDIA_DOWNLOAD_OPTIONS } from "@/lib/mediaOptions";
import { applyTheme, normalizeThemeMode, type ThemeMode } from "@/lib/theme";
import { cacheLocale, normalizeLocale, type Locale } from "@/lib/i18n";

export interface SubtitleTrack {
  lang: string;
  name: string;
  is_auto: boolean;
}

export type SubtitleMode = "none" | "sidecar" | "embed";

export type AudioExtractFormat = "none" | "mp3" | "m4a" | "flac";

export interface MediaDownloadOptions {
  prefer_compatible_mp4: boolean;
  audio_format: AudioExtractFormat;
  subtitle_mode: SubtitleMode;
  subtitle_langs: string[];
  include_auto_subtitles: boolean;
  clip_start?: string;
  clip_end?: string;
  sponsorblock_remove?: boolean;
  archive_markdown?: boolean;
  download_danmaku?: boolean;
  live_from_start?: boolean;
}

export type ProxyAction = "direct" | "global" | "custom";

export interface ProxyRule {
  pattern: string;
  action: ProxyAction;
  custom_proxy: string;
  enabled: boolean;
}

export type MediaToolAction =
  | "compatible_mp4"
  | "to_gif"
  | "extract_cover"
  | "compress_video";

export interface MediaToolResult {
  output_path: string;
  action: MediaToolAction;
  size_bytes: number;
}

export interface PlaylistItemPreview {
  index: number;
  title: string;
  url: string;
  thumbnail: string | null;
  duration: number | null;
  media_type: "Video" | "Image";
}

export interface VideoFormat {
  format_id: string;
  ext: string;
  height: number | null;
  width: number | null;
  fps: number | null;
  filesize: number | null;
  format_note: string | null;
  vcodec: string | null;
  acodec: string | null;
}

export interface VideoInfo {
  id: string;
  title: string;
  duration: number | null;
  thumbnail: string | null;
  uploader: string | null;
  webpage_url: string;
  playlist_url: string | null;
  playlist_title: string | null;
  formats: VideoFormat[];
  subtitles?: SubtitleTrack[];
  media_type: "Video" | "Image";
  is_playlist: boolean;
  playlist_count: number | null;
  current_index: number | null;
  ffmpeg_available: boolean;
  browser_used: string | null;
  browser_cookie_file: string | null;
}

export type TaskStatus =
  | "Pending"
  | "Downloading"
  | "Paused"
  | "Completed"
  | "Failed"
  | "Cancelled";

export type TaskType = "Video" | "Image" | "File" | "Torrent";

interface FragmentProgress {
  completed: number;
  total: number | null;
  parallelism: number;
}

export interface DownloadTask {
  id: string;
  created_at: number;
  url: string;
  task_type: TaskType;
  title: string;
  format_id: string;
  is_playlist: boolean;
  playlist_index: number | null;
  playlist_count: number | null;
  group_id?: string | null;
  group_title?: string | null;
  group_url?: string | null;
  group_dir?: string | null;
  group_index?: number | null;
  group_count?: number | null;
  status: TaskStatus;
  progress: number;
  speed: string;
  eta: string;
  error: string | null;
  thumbnail: string | null;
  filepath: string | null;
  file_missing?: boolean;
  browser: string | null;
  browser_cookie_file: string | null;
  downloaded_bytes: number;
  total_bytes: number;
  transfer_lanes?: number;
  fragments?: FragmentProgress;
  temp_filepath: string | null;
  aria2_gid: string | null;
  options?: MediaDownloadOptions;
}

export interface DownloadProgress {
  task_id: string;
  percent: number;
  speed: string;
  eta: string;
  downloaded_bytes: number;
  total_bytes: number;
  transfer_lanes?: number;
  fragments?: FragmentProgress;
  status: TaskStatus;
  filepath: string | null;
}

export interface AppConfig {
  download_path: string;
  max_concurrent: number;
  file_download_concurrency: number;
  video_fragment_concurrency: number;
  default_format: string;
  filename_template: string;
  proxy: string;
  proxy_rules?: ProxyRule[];
  preferred_browser: string;
  auto_update_ytdlp: boolean;
  speed_limit_kbps?: number;
  organize_mode?: string;
  theme?: ThemeMode;
  close_to_tray?: boolean;
  notify_on_complete?: boolean;
  language?: Locale;
  clipboard_watch?: boolean;
  torrent_engine_preference?: "auto" | "aria2" | "qbittorrent";
  max_auto_retries?: number;
  post_queue_action?: "" | "none" | "sleep" | "shutdown";
  schedule_enabled?: boolean;
  schedule_start_hour?: number;
  schedule_end_hour?: number;
  local_api_enabled?: boolean;
  local_api_port?: number;
  local_api_token?: string;
  webhook_url?: string;
}

export interface Subscription {
  id: string;
  url: string;
  title: string;
  thumbnail: string | null;
  enabled: boolean;
  check_interval_minutes: number;
  format_id: string;
  options: MediaDownloadOptions;
  seen_ids: string[];
  last_checked_at: number | null;
  last_error: string | null;
  total_downloaded: number;
  is_live_monitor?: boolean;
  created_at: number;
}

export interface SubscriptionCheckResult {
  subscription_id: string;
  title: string;
  new_items_queued: number;
  error: string | null;
}

export interface MultiUrlDownloadResult {
  started: number;
  failed: string[];
}

export interface PendingBatchImport {
  urls: string[];
  mode: "media" | "file";
}

export type AppUpdateResult =
  | {
      status: "not_available";
      currentVersion: string;
      message: string;
    }
  | {
      status: "installed";
      currentVersion: string;
      message: string;
      notes: string | null;
      version: string;
    };

export interface BrowserUrlRequest {
  id: string;
  url: string;
  source?: string | null;
  createdAt: number;
}

interface DownloadState {
  // Video info parsing
  inputUrl: string;
  browserHandoffSeq: number;
  videoInfo: VideoInfo | null;
  isParsing: boolean;
  parseError: string | null;
  authRequiredUrl: string | null;

  // Download tasks
  tasks: DownloadTask[];
  subscriptions: Subscription[];

  // Config
  config: AppConfig | null;
  appVersion: string | null;

  // UI state
  selectedFormat: string;
  downloadOptions: MediaDownloadOptions;
  pendingBatchImport: PendingBatchImport | null;

  // Actions
  setInputUrl: (url: string) => void;
  openBatchImport: (urls: string[], mode?: "media" | "file") => void;
  closeBatchImport: () => void;
  handleBrowserOpenUrl: (request: BrowserUrlRequest) => Promise<void>;
  initBrowserExtensionListener: () => Promise<() => void>;
  parseUrl: (
    url: string,
    browser?: "chrome" | "edge" | "firefox",
    cookieFile?: string
  ) => Promise<void>;
  cancelParse: () => Promise<void>;
  fetchPlaylistItems: () => Promise<PlaylistItemPreview[]>;
  startDownload: (
    url: string,
    formatId: string,
    options?: MediaDownloadOptions
  ) => Promise<void>;
  startBatchDownload: (
    url: string,
    formatId: string,
    selectedIndices?: number[],
    options?: MediaDownloadOptions
  ) => Promise<void>;
  startImageDownload: (all: boolean, selectedIndices?: number[]) => Promise<void>;
  startFileDownload: (url: string, filename?: string) => Promise<void>;
  startTorrentDownload: (magnet: string) => Promise<void>;
  startTorrentFileDownload: (torrentPath: string) => Promise<void>;
  startMultiUrlDownload: (
    urls: string[],
    mode?: "media" | "file",
    options?: MediaDownloadOptions
  ) => Promise<MultiUrlDownloadResult>;
  readTextFileUrls: (path: string) => Promise<string[]>;
  pauseAllFileDownloads: () => Promise<number>;
  resumeAllFileDownloads: () => Promise<number>;
  cancelAllActiveMediaTasks: () => Promise<number>;
  retryAllFailedTasks: (scope: "media" | "file") => Promise<number>;
  pauseFileDownload: (taskId: string) => Promise<void>;
  resumeFileDownload: (taskId: string) => Promise<void>;
  cancelFileDownload: (taskId: string) => Promise<void>;
  pauseTorrentDownload: (taskId: string) => Promise<void>;
  resumeTorrentDownload: (taskId: string) => Promise<void>;
  cancelTorrentDownload: (taskId: string) => Promise<void>;
  showQbittorrent: () => Promise<void>;
  retryDownload: (taskId: string) => Promise<void>;
  cancelDownload: (taskId: string) => Promise<void>;
  openDownload: (taskId: string) => Promise<void>;
  revealDownload: (taskId: string) => Promise<void>;
  removeTask: (taskId: string, deleteFiles?: boolean) => Promise<void>;
  openGroupFolder: (groupId: string) => Promise<void>;
  cancelGroup: (groupId: string) => Promise<void>;
  removeGroup: (groupId: string, deleteFiles?: boolean) => Promise<void>;
  retryGroupFailed: (groupId: string) => Promise<void>;
  clearHistory: (deleteFiles?: boolean) => Promise<number>;
  clearInvalidRecords: () => Promise<number>;
  refreshTasks: () => Promise<void>;
  loadConfig: () => Promise<void>;
  loadAppVersion: () => Promise<void>;
  saveConfig: (config: AppConfig) => Promise<void>;
  setThemeMode: (theme: ThemeMode) => Promise<void>;
  setLanguageMode: (language: Locale) => Promise<void>;
  getTaskDiagnostics: (taskId: string) => Promise<string>;
  loadSubscriptions: () => Promise<void>;
  addSubscription: (
    url: string,
    checkIntervalMinutes: number,
    downloadLatestCount: number,
    options?: MediaDownloadOptions,
    isLiveMonitor?: boolean
  ) => Promise<Subscription>;
  getBuiltinCnDirectRules: () => Promise<ProxyRule[]>;
  runMediaTool: (
    inputPath: string,
    action: MediaToolAction,
    opts?: {
      gif_fps?: number;
      gif_width?: number;
      cover_timestamp_secs?: number;
      compress_crf?: number;
    }
  ) => Promise<MediaToolResult>;
  downloadBilibiliDanmaku: (url: string, videoPath: string) => Promise<string>;
  removeSubscription: (id: string) => Promise<void>;
  toggleSubscription: (id: string, enabled: boolean) => Promise<void>;
  checkSubscription: (id: string) => Promise<SubscriptionCheckResult>;
  checkAllSubscriptions: () => Promise<SubscriptionCheckResult[]>;
  updateYtdlp: () => Promise<string>;
  installAppUpdate: (onProgress?: (message: string) => void) => Promise<AppUpdateResult>;
  setSelectedFormat: (format: string) => void;
  setDownloadOptions: (patch: Partial<MediaDownloadOptions>) => void;
  resetDownloadOptions: () => void;
  clearVideoInfo: () => void;
  initProgressListener: () => Promise<() => void>;
}

let parseRequestId = 0;
let taskRefreshRequestId = 0;
const handledBrowserRequestIds = new Set<string>();

function sortTasksNewestFirst(tasks: DownloadTask[]): DownloadTask[] {
  return [...tasks].sort((left, right) => right.created_at - left.created_at);
}

function mergeRefreshedTasks(
  currentTasks: DownloadTask[],
  refreshedTasks: DownloadTask[],
  tasksAtRequest: Map<string, DownloadTask>
): DownloadTask[] {
  const currentById = new Map(currentTasks.map((task) => [task.id, task]));
  return sortTasksNewestFirst(
    refreshedTasks.map((task) => {
      const current = currentById.get(task.id);
      if (!current) return task;
      const refreshedIsActive =
        task.status === "Downloading" || task.status === "Pending";
      if (task.task_type === "File") {
        return !isTerminalTask(task) && current !== tasksAtRequest.get(task.id)
          ? current
          : task;
      }
      if (current.status === "Downloading" && refreshedIsActive) {
        const currentIsNewer = current.progress > task.progress;
        return {
          ...task,
          status: "Downloading",
          progress: Math.max(current.progress, task.progress),
          speed: currentIsNewer ? current.speed : task.speed,
          eta: currentIsNewer ? current.eta : task.eta,
          fragments: current !== tasksAtRequest.get(task.id) ? current.fragments : task.fragments,
        };
      }
      if (task.status !== "Downloading") return task;
      return { ...task, progress: Math.max(current.progress, task.progress) };
    })
  );
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function updateInstallError(error: unknown): Error {
  const message = errorMessage(error);
  if (message.toLowerCase().includes("signature")) {
    return new Error(
      "更新包签名验证失败，请稍后重试或从 GitHub Releases 手动下载安装"
    );
  }
  return new Error(`安装应用更新失败：${message}`);
}

export const useDownloadStore = create<DownloadState>((set, get) => ({
  inputUrl: "",
  browserHandoffSeq: 0,
  videoInfo: null,
  isParsing: false,
  parseError: null,
  authRequiredUrl: null,
  tasks: [],
  subscriptions: [],
  config: null,
  appVersion: null,
  selectedFormat: "best",
  downloadOptions: { ...DEFAULT_MEDIA_DOWNLOAD_OPTIONS },
  pendingBatchImport: null,

  setInputUrl: (url: string) => set({ inputUrl: url }),
  openBatchImport: (urls: string[], mode: "media" | "file" = "media") =>
    set({ pendingBatchImport: { urls, mode } }),
  closeBatchImport: () => set({ pendingBatchImport: null }),

  handleBrowserOpenUrl: async (request: BrowserUrlRequest) => {
    const trimmedUrl = request?.url?.trim();
    if (!trimmedUrl) return;
    if (request.id && handledBrowserRequestIds.has(request.id)) {
      return;
    }
    if (request.id) {
      handledBrowserRequestIds.add(request.id);
      if (handledBrowserRequestIds.size > 100) {
        const oldest = handledBrowserRequestIds.values().next().value;
        if (oldest) handledBrowserRequestIds.delete(oldest);
      }
    }
    set((state) => ({
      inputUrl: trimmedUrl,
      browserHandoffSeq: state.browserHandoffSeq + 1,
    }));
    await get().parseUrl(trimmedUrl);
  },

  initBrowserExtensionListener: async () => {
    const unlistenOpen = await listen<BrowserUrlRequest>(
      "browser-extension-open-url",
      (event) => {
        void get().handleBrowserOpenUrl(event.payload);
      }
    );
    const unlistenRemoved = await listen<string>(
      "download-task-removed",
      (event) => {
        const removedId = event.payload;
        if (!removedId) return;
        set((state) => ({
          tasks: state.tasks.filter((task) => task.id !== removedId),
        }));
      }
    );

    try {
      const pending = await invoke<BrowserUrlRequest | null>(
        "consume_pending_browser_url"
      );
      if (pending) {
        void get().handleBrowserOpenUrl(pending);
      }
    } catch (error) {
      console.error("Failed to consume pending browser URL:", error);
    }

    return () => {
      unlistenOpen();
      unlistenRemoved();
    };
  },

  parseUrl: async (url: string, browser, cookieFile) => {
    const requestId = String(++parseRequestId);
    set({
      isParsing: true,
      parseError: null,
      authRequiredUrl: null,
      videoInfo: null,
    });
    try {
      const info = await invoke<VideoInfo>("parse_url", {
        url,
        requestId,
        browser: browser || null,
        cookieFile: cookieFile || null,
      });
      if (requestId !== String(parseRequestId)) return;
      const preferredFormat = get().config?.default_format || "best";
      const selectedFormat =
        info.media_type === "Image"
          ? "image"
          : preferredFormat.includes("+") && !info.ffmpeg_available
          ? "best"
          : preferredFormat;
      set({
        videoInfo: info,
        isParsing: false,
        selectedFormat,
        downloadOptions: { ...DEFAULT_MEDIA_DOWNLOAD_OPTIONS },
        config:
          browser && get().config
            ? { ...get().config!, preferred_browser: browser }
            : get().config,
      });
    } catch (e) {
      if (requestId !== String(parseRequestId)) return;
      const message = e instanceof Error ? e.message : String(e);
      const attemptedBrowser = browser || get().config?.preferred_browser;
      const browserLabel =
        attemptedBrowser === "chrome"
          ? "Chrome"
          : attemptedBrowser === "edge"
            ? "Edge"
            : attemptedBrowser === "firefox"
              ? "Firefox"
              : null;
      const canConnectChrome = attemptedBrowser === "chrome" && supportsChromeSessionBridge(url);
      if (message.startsWith("DOUYIN_SESSION_ERROR:")) {
        set({
          isParsing: false,
          authRequiredUrl: null,
          parseError: "无需登录，但暂时未能建立抖音匿名会话，请重试",
        });
        return;
      }
      if (message.startsWith("BROWSER_COOKIE_ENCRYPTED:")) {
        set({
          isParsing: false,
          authRequiredUrl: url,
          parseError: canConnectChrome
            ? "Chrome 阻止直接读取登录状态，请点击“连接 Chrome”启用登录同步，或导入 cookies.txt；连接后无需关闭浏览器"
            : browserLabel
            ? `${browserLabel} 的新版安全机制阻止应用直接读取 Cookie，这不是关闭浏览器能解决的问题，请尝试其他浏览器`
            : "浏览器的新版安全机制阻止应用直接读取 Cookie，请尝试其他浏览器",
        });
        return;
      }
      if (message.startsWith("BROWSER_COOKIE_ERROR:")) {
        set({
          isParsing: false,
          authRequiredUrl: url,
          parseError: canConnectChrome
            ? "Chrome 登录状态暂时无法读取，请点击“连接 Chrome”启用登录同步，或导入 cookies.txt；连接后无需关闭浏览器"
            : browserLabel
            ? `无法读取 ${browserLabel} Cookie。请完全退出 ${browserLabel}（包括后台进程）后重试，或改用其他浏览器`
            : "无法读取浏览器 Cookie，请完全退出对应浏览器后重试",
        });
        return;
      }
      if (message.startsWith("AUTH_REQUIRED:")) {
        set({
          isParsing: false,
          authRequiredUrl: url,
          parseError: browserLabel
            ? `未能使用 ${browserLabel} 登录状态，请确认浏览器已登录或尝试其他浏览器`
            : "此内容需要登录后才能解析",
        });
        return;
      }
      if (message.startsWith("DRM_PROTECTED:")) {
        set({
          isParsing: false,
          parseError: "此媒体受 DRM 保护，无法下载",
        });
        return;
      }
      set({
        isParsing: false,
        parseError: message,
      });
    }
  },

  fetchPlaylistItems: async () => {
    const { videoInfo } = get();
    if (!videoInfo) {
      throw new Error("当前没有已解析的媒体链接");
    }
    const targetUrl = videoInfo.playlist_url || videoInfo.webpage_url;
    return invoke<PlaylistItemPreview[]>("fetch_playlist_items", {
      url: targetUrl,
      browser: videoInfo.browser_used || null,
      browserCookieFile: videoInfo.browser_cookie_file || null,
      fallbackTitle: videoInfo.playlist_title || videoInfo.title || null,
      fallbackThumbnail: videoInfo.thumbnail || null,
      playlistCount: videoInfo.playlist_count ?? null,
      mediaType: videoInfo.media_type,
    });
  },

  startDownload: async (url: string, formatId: string, options?: MediaDownloadOptions) => {
    try {
      const { videoInfo, downloadOptions } = get();
      const resolvedOptions = options ?? downloadOptions;
      await invoke<string>("start_download", {
        url,
        formatId,
        title: videoInfo?.title || null,
        uploader: videoInfo?.uploader || null,
        thumbnail: videoInfo?.thumbnail || null,
        browser: videoInfo?.browser_used || null,
        browserCookieFile: videoInfo?.browser_cookie_file || null,
        options: resolvedOptions,
      });
      await get().refreshTasks();
    } catch (e) {
      const error = e instanceof Error ? e.message : String(e);
      set({ parseError: error });
      throw new Error(error);
    }
  },

  cancelParse: async () => {
    const requestId = String(parseRequestId);
    parseRequestId += 1;
    await invoke("cancel_parse", { requestId });
  },

  startBatchDownload: async (
    url: string,
    formatId: string,
    selectedIndices?: number[],
    options?: MediaDownloadOptions
  ) => {
    try {
      const { videoInfo, downloadOptions } = get();
      const resolvedOptions = options ?? downloadOptions;
      await invoke<string[]>("start_batch_download", {
        url,
        formatId,
        title: videoInfo
          ? videoInfo.playlist_title || videoInfo.title
          : null,
        uploader: videoInfo?.uploader || null,
        thumbnail: videoInfo?.thumbnail || null,
        browser: videoInfo?.browser_used || null,
        browserCookieFile: videoInfo?.browser_cookie_file || null,
        playlistCount: videoInfo?.playlist_count ?? null,
        selectedIndices:
          selectedIndices && selectedIndices.length > 0 ? selectedIndices : null,
        options: resolvedOptions,
      });
      await get().refreshTasks();
    } catch (e) {
      const error = e instanceof Error ? e.message : String(e);
      set({ parseError: error });
      throw new Error(error);
    }
  },

  startImageDownload: async (all: boolean, selectedIndices?: number[]) => {
    try {
      const { videoInfo } = get();
      if (!videoInfo || videoInfo.media_type !== "Image") {
        throw new Error("当前解析结果不是图片");
      }
      await invoke<string[]>("start_image_download", {
        url: videoInfo.playlist_url || videoInfo.webpage_url,
        title: videoInfo.title || null,
        uploader: videoInfo.uploader || null,
        thumbnail: videoInfo.thumbnail || null,
        browser: videoInfo.browser_used || null,
        browserCookieFile: videoInfo.browser_cookie_file || null,
        currentIndex: videoInfo.current_index || 1,
        playlistCount: videoInfo.playlist_count || 1,
        all,
        selectedIndices:
          selectedIndices && selectedIndices.length > 0 ? selectedIndices : null,
      });
      await get().refreshTasks();
    } catch (e) {
      const error = e instanceof Error ? e.message : String(e);
      set({ parseError: error });
      throw new Error(error);
    }
  },

  startFileDownload: async (url: string, filename) => {
    try {
      await invoke<string>("start_file_download", {
        url,
        filename: filename?.trim() || null,
      });
      await get().refreshTasks();
    } catch (e) {
      const error = e instanceof Error ? e.message : String(e);
      throw new Error(error);
    }
  },

  startTorrentDownload: async (magnet: string) => {
    try {
      await invoke<string>("start_torrent_download", { magnet });
      await get().refreshTasks();
    } catch (e) {
      const error = e instanceof Error ? e.message : String(e);
      throw new Error(error);
    }
  },

  startTorrentFileDownload: async (torrentPath: string) => {
    try {
      await invoke<string>("start_torrent_file_download", { torrentPath });
      await get().refreshTasks();
    } catch (e) {
      const error = e instanceof Error ? e.message : String(e);
      throw new Error(error);
    }
  },

  startMultiUrlDownload: async (urls, mode = "media", options) => {
    try {
      const result = await invoke<MultiUrlDownloadResult>("start_multi_url_download", {
        urls,
        formatId: get().config?.default_format || "best",
        options: options ?? DEFAULT_MEDIA_DOWNLOAD_OPTIONS,
        mode,
      });
      await get().refreshTasks();
      return result;
    } catch (e) {
      const error = e instanceof Error ? e.message : String(e);
      throw new Error(error);
    }
  },

  readTextFileUrls: async (path: string) => invoke<string[]>("read_text_file_urls", { path }),

  pauseAllFileDownloads: async () => {
    const count = await invoke<number>("pause_all_file_downloads");
    await get().refreshTasks();
    return count;
  },

  resumeAllFileDownloads: async () => {
    const count = await invoke<number>("resume_all_file_downloads");
    await get().refreshTasks();
    return count;
  },

  cancelAllActiveMediaTasks: async () => {
    const count = await invoke<number>("cancel_all_active_media_tasks");
    await get().refreshTasks();
    return count;
  },

  retryAllFailedTasks: async (scope) => {
    const count = await invoke<number>("retry_all_failed_tasks", { scope });
    await get().refreshTasks();
    return count;
  },

  pauseFileDownload: async (taskId: string) => {
    await invoke("pause_file_download", { taskId });
    await get().refreshTasks();
  },

  resumeFileDownload: async (taskId: string) => {
    await invoke("resume_file_download", { taskId });
    await get().refreshTasks();
  },

  cancelFileDownload: async (taskId: string) => {
    await invoke("cancel_file_download", { taskId });
    await get().refreshTasks();
  },

  pauseTorrentDownload: async (taskId: string) => {
    await invoke("pause_torrent_download", { taskId });
    await get().refreshTasks();
  },

  resumeTorrentDownload: async (taskId: string) => {
    await invoke("resume_torrent_download", { taskId });
    await get().refreshTasks();
  },

  cancelTorrentDownload: async (taskId: string) => {
    await invoke("cancel_torrent_download", { taskId });
    await get().refreshTasks();
  },

  showQbittorrent: async () => {
    await invoke("show_qbittorrent");
  },

  retryDownload: async (taskId: string) => {
    try {
      const newTaskId = await invoke<string>("retry_download", { taskId });
      if (newTaskId) {
        await get().refreshTasks();
      }
    } catch (e) {
      console.error("Failed to retry:", e);
      throw e;
    }
  },

  cancelDownload: async (taskId: string) => {
    try {
      await invoke("cancel_download", { taskId });
      await get().refreshTasks();
    } catch (e) {
      console.error("Failed to cancel:", e);
      throw e;
    }
  },

  openDownload: async (taskId: string) => {
    await invoke("open_download", { taskId });
  },

  revealDownload: async (taskId: string) => {
    await invoke("reveal_download", { taskId });
  },

  removeTask: async (taskId: string, deleteFiles = false) => {
    await invoke("remove_task", { taskId, deleteFiles });
    await get().refreshTasks();
  },

  openGroupFolder: async (groupId: string) => {
    await invoke("open_group_folder", { groupId });
  },

  cancelGroup: async (groupId: string) => {
    await invoke<number>("cancel_group", { groupId });
    await get().refreshTasks();
  },

  removeGroup: async (groupId: string, deleteFiles = false) => {
    try {
      await invoke<number>("remove_group", { groupId, deleteFiles });
    } finally {
      await get().refreshTasks();
    }
  },

  retryGroupFailed: async (groupId: string) => {
    await invoke<string[]>("retry_group_failed", { groupId });
    await get().refreshTasks();
  },

  clearHistory: async (deleteFiles = false) => {
    if (!deleteFiles) {
      const removed = await invoke<number>("clear_history", { deleteFiles: false });
      set((state) => ({
        tasks: state.tasks.filter((task) => !isTerminalTask(task)),
      }));
      return removed;
    }
    try {
      const removed = await invoke<number>("clear_history", { deleteFiles: true });
      set((state) => ({
        tasks: state.tasks.filter((task) => !isTerminalTask(task)),
      }));
      return removed;
    } catch (error) {
      await get().refreshTasks();
      throw error;
    }
  },

  clearInvalidRecords: async () => {
    const removedIds = new Set(await invoke<string[]>("clear_invalid_records"));
    // Ignore refreshes started before cleanup so deleted records stay deleted.
    taskRefreshRequestId += 1;
    set((state) => ({ tasks: state.tasks.filter((task) => !removedIds.has(task.id)) }));
    return removedIds.size;
  },

  refreshTasks: async () => {
    const requestId = ++taskRefreshRequestId;
    const tasksAtRequest = new Map(get().tasks.map((task) => [task.id, task]));
    try {
      const tasks = await invoke<DownloadTask[]>("get_tasks");
      if (requestId === taskRefreshRequestId) {
        set((state) => ({
          tasks: mergeRefreshedTasks(state.tasks, tasks, tasksAtRequest),
        }));
      }
    } catch (e) {
      console.error("Failed to refresh tasks:", e);
    }
  },

  loadConfig: async () => {
    try {
      const config = await invoke<AppConfig>("get_config");
      applyTheme(normalizeThemeMode(config.theme));
      cacheLocale(normalizeLocale(config.language));
      set({ config });
    } catch (e) {
      console.error("Failed to load config:", e);
    }
  },

  saveConfig: async (config: AppConfig) => {
    try {
      await invoke("set_config", { config });
      applyTheme(normalizeThemeMode(config.theme));
      cacheLocale(normalizeLocale(config.language));
      set({ config });
    } catch (e) {
      console.error("Failed to save config:", e);
      throw e;
    }
  },

  setThemeMode: async (theme: ThemeMode) => {
    applyTheme(theme);
    const current = get().config;
    if (!current) return;
    const nextConfig: AppConfig = { ...current, theme };
    set({ config: nextConfig });
    try {
      await invoke("set_config", { config: nextConfig });
    } catch (e) {
      console.error("Failed to persist theme:", e);
    }
  },

  setLanguageMode: async (language: Locale) => {
    cacheLocale(language);
    const current = get().config;
    if (!current) return;
    const nextConfig: AppConfig = { ...current, language };
    set({ config: nextConfig });
    try {
      await invoke("set_config", { config: nextConfig });
    } catch (e) {
      console.error("Failed to persist language:", e);
    }
  },

  getTaskDiagnostics: async (taskId: string) =>
    invoke<string>("get_task_diagnostics", { taskId }),

  loadSubscriptions: async () => {
    try {
      const subscriptions = await invoke<Subscription[]>("list_subscriptions");
      set({ subscriptions });
    } catch (e) {
      console.error("Failed to load subscriptions:", e);
    }
  },

  addSubscription: async (
    url: string,
    checkIntervalMinutes: number,
    downloadLatestCount: number,
    options?: MediaDownloadOptions,
    isLiveMonitor?: boolean
  ) => {
    const created = await invoke<Subscription>("add_subscription", {
      url,
      checkIntervalMinutes,
      downloadLatestCount,
      options: options ?? DEFAULT_MEDIA_DOWNLOAD_OPTIONS,
      isLiveMonitor: Boolean(isLiveMonitor),
    });
    await get().loadSubscriptions();
    if (downloadLatestCount > 0) {
      await get().refreshTasks();
    }
    return created;
  },

  getBuiltinCnDirectRules: async () => {
    return invoke<ProxyRule[]>("get_builtin_cn_direct_rules");
  },

  runMediaTool: async (inputPath, action, opts) => {
    return invoke<MediaToolResult>("run_media_tool", {
      request: {
        input_path: inputPath,
        action,
        ...opts,
      },
    });
  },

  downloadBilibiliDanmaku: async (url, videoPath) => {
    return invoke<string>("download_bilibili_danmaku", {
      url,
      videoPath,
    });
  },

  removeSubscription: async (id: string) => {
    await invoke("remove_subscription", { id });
    set((state) => ({
      subscriptions: state.subscriptions.filter((item) => item.id !== id),
    }));
  },

  toggleSubscription: async (id: string, enabled: boolean) => {
    const updated = await invoke<Subscription>("toggle_subscription", {
      id,
      enabled,
    });
    set((state) => ({
      subscriptions: state.subscriptions.map((item) =>
        item.id === id ? updated : item
      ),
    }));
  },

  checkSubscription: async (id: string) => {
    const result = await invoke<SubscriptionCheckResult>("check_subscription", {
      id,
    });
    await get().loadSubscriptions();
    if (result.new_items_queued > 0) {
      await get().refreshTasks();
    }
    return result;
  },

  checkAllSubscriptions: async () => {
    const results = await invoke<SubscriptionCheckResult[]>("check_all_subscriptions");
    await get().loadSubscriptions();
    if (results.some((item) => item.new_items_queued > 0)) {
      await get().refreshTasks();
    }
    return results;
  },

  loadAppVersion: async () => {
    const appVersion = await getVersion();
    set({ appVersion });
  },

  updateYtdlp: async () => invoke<string>("update_ytdlp"),

  installAppUpdate: async (onProgress) => {
    onProgress?.("正在检查应用更新");

    let currentVersion = get().appVersion;
    if (!currentVersion) {
      currentVersion = await getVersion();
      set({ appVersion: currentVersion });
    }

    let proxy: string | undefined;
    try {
      const resolvedProxy = await invoke<string | null>("get_updater_proxy");
      if (typeof resolvedProxy === "string" && resolvedProxy.trim()) {
        proxy = resolvedProxy.trim();
      }
    } catch {
      const configuredProxy = get().config?.proxy?.trim();
      if (configuredProxy) {
        proxy = configuredProxy;
      }
    }

    let update;
    try {
      update = await check(proxy ? { timeout: 30000, proxy } : { timeout: 30000 });
    } catch (error) {
      throw new Error(`无法检查应用更新：${errorMessage(error)}`);
    }

    if (!update) {
      return {
        status: "not_available",
        currentVersion,
        message: `当前已是最新版本 ${currentVersion}`,
      };
    }

    let downloaded = 0;
    let total: number | undefined;
    onProgress?.(`发现新版本 ${update.version}`);

    const describeProgress = (event: DownloadEvent) => {
      switch (event.event) {
        case "Started":
          total = event.data.contentLength;
          downloaded = 0;
          onProgress?.(
            total
              ? `正在下载 ${update.version}，0%`
              : `正在下载 ${update.version}`
          );
          break;
        case "Progress":
          downloaded += event.data.chunkLength;
          if (total && total > 0) {
            const percent = Math.min(99, Math.floor((downloaded / total) * 100));
            onProgress?.(`正在下载 ${update.version}，${percent}%`);
          } else {
            onProgress?.(`正在下载 ${update.version}`);
          }
          break;
        case "Finished":
          onProgress?.(`下载完成，正在安装 ${update.version}`);
          break;
      }
    };

    try {
      await update.downloadAndInstall(describeProgress, { timeout: 600000 });
    } catch (error) {
      throw updateInstallError(error);
    }

    return {
      status: "installed",
      currentVersion: update.currentVersion || currentVersion,
      notes:
        typeof update.body === "string" && update.body.trim()
          ? update.body.trim()
          : null,
      version: update.version,
      message: `版本 ${update.version} 已安装，重启后生效`,
    };
  },

  setSelectedFormat: (format: string) => set({ selectedFormat: format }),

  setDownloadOptions: (patch: Partial<MediaDownloadOptions>) =>
    set((state) => ({
      downloadOptions: { ...state.downloadOptions, ...patch },
    })),

  resetDownloadOptions: () =>
    set({ downloadOptions: { ...DEFAULT_MEDIA_DOWNLOAD_OPTIONS } }),

  clearVideoInfo: () => {
    void get().cancelParse().catch((error) => {
      console.error("Failed to cancel URL parsing:", error);
    });
    set({
      videoInfo: null,
      isParsing: false,
      parseError: null,
      authRequiredUrl: null,
      downloadOptions: { ...DEFAULT_MEDIA_DOWNLOAD_OPTIONS },
    });
  },

  initProgressListener: async () => {
    const unlistenTaskAdded = await listen<DownloadTask>(
      "download-task-added",
      (event) => {
        const addedTask = event.payload;
        set((state) => {
          if (!state.tasks.some((task) => task.id === addedTask.id)) {
            return { tasks: [addedTask, ...state.tasks] };
          }

          return {
            tasks: state.tasks.map((task) =>
              task.id === addedTask.id ? addedTask : task
            ),
          };
        });
      }
    );

    let unlistenProgress: (() => void) | undefined;
    try {
      unlistenProgress = await listen<DownloadProgress>(
        "download-progress",
        (event) => {
          const progress = event.payload;
          if (!get().tasks.some((task) => task.id === progress.task_id)) {
            void get().refreshTasks();
            return;
          }
          set((state) => ({
            tasks: state.tasks.map((task) => {
              if (task.id === progress.task_id) {
                return {
                  ...task,
                  progress:
                    task.task_type !== "Video"
                      ? progress.percent
                      : Math.max(task.progress, progress.percent),
                  speed: progress.speed,
                  eta: progress.eta,
                  status: progress.status,
                  transfer_lanes: progress.transfer_lanes,
                  fragments: progress.fragments,
                  filepath: progress.filepath ?? task.filepath,
                  downloaded_bytes:
                    task.task_type !== "Video"
                      ? progress.downloaded_bytes
                      : progress.downloaded_bytes || task.downloaded_bytes,
                  total_bytes:
                    task.task_type !== "Video"
                      ? progress.total_bytes
                      : progress.total_bytes || task.total_bytes,
                };
              }
              return task;
            }),
          }));
          if (
            progress.status === "Completed" ||
            progress.status === "Failed" ||
            progress.status === "Cancelled"
          ) {
            void get().refreshTasks();
          }
        }
      );
    } catch (error) {
      unlistenTaskAdded();
      throw error;
    }

    return () => {
      unlistenTaskAdded();
      unlistenProgress?.();
    };
  },
}));
