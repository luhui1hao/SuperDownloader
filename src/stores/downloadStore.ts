import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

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
  formats: VideoFormat[];
  is_playlist: boolean;
  playlist_count: number | null;
  ffmpeg_available: boolean;
}

export type TaskStatus =
  | "Pending"
  | "Downloading"
  | "Paused"
  | "Completed"
  | "Failed"
  | "Cancelled";

export interface DownloadTask {
  id: string;
  url: string;
  title: string;
  format_id: string;
  is_playlist: boolean;
  status: TaskStatus;
  progress: number;
  speed: string;
  eta: string;
  error: string | null;
  thumbnail: string | null;
  filepath: string | null;
}

export interface DownloadProgress {
  task_id: string;
  percent: number;
  speed: string;
  eta: string;
  downloaded_bytes: number;
  total_bytes: number;
  status: TaskStatus;
  filepath: string | null;
}

export interface AppConfig {
  download_path: string;
  max_concurrent: number;
  default_format: string;
  filename_template: string;
  proxy: string;
}

interface DownloadState {
  // Video info parsing
  videoInfo: VideoInfo | null;
  isParsing: boolean;
  parseError: string | null;

  // Download tasks
  tasks: DownloadTask[];

  // Config
  config: AppConfig | null;

  // UI state
  selectedFormat: string;

  // Actions
  parseUrl: (url: string) => Promise<void>;
  startDownload: (url: string, formatId: string) => Promise<void>;
  startBatchDownload: (url: string, formatId: string) => Promise<void>;
  retryDownload: (taskId: string) => Promise<void>;
  cancelDownload: (taskId: string) => Promise<void>;
  openDownload: (taskId: string) => Promise<void>;
  revealDownload: (taskId: string) => Promise<void>;
  removeTask: (taskId: string) => Promise<void>;
  refreshTasks: () => Promise<void>;
  loadConfig: () => Promise<void>;
  saveConfig: (config: AppConfig) => Promise<void>;
  setSelectedFormat: (format: string) => void;
  clearVideoInfo: () => void;
  initProgressListener: () => Promise<() => void>;
}

export const useDownloadStore = create<DownloadState>((set, get) => ({
  videoInfo: null,
  isParsing: false,
  parseError: null,
  tasks: [],
  config: null,
  selectedFormat: "best",

  parseUrl: async (url: string) => {
    set({ isParsing: true, parseError: null, videoInfo: null });
    try {
      const info = await invoke<VideoInfo>("parse_url", { url });
      const preferredFormat = get().config?.default_format || "best";
      const selectedFormat =
        preferredFormat.includes("+") && !info.ffmpeg_available
          ? "best"
          : preferredFormat;
      set({
        videoInfo: info,
        isParsing: false,
        selectedFormat,
      });
    } catch (e) {
      set({
        isParsing: false,
        parseError: e instanceof Error ? e.message : String(e),
      });
    }
  },

  startDownload: async (url: string, formatId: string) => {
    try {
      const { videoInfo } = get();
      await invoke<string>("start_download", {
        url,
        formatId,
        title: videoInfo?.title || null,
        thumbnail: videoInfo?.thumbnail || null,
      });
      await get().refreshTasks();
    } catch (e) {
      const error = e instanceof Error ? e.message : String(e);
      set({ parseError: error });
      throw new Error(error);
    }
  },

  startBatchDownload: async (url: string, formatId: string) => {
    try {
      const { videoInfo } = get();
      await invoke<string>("start_batch_download", {
        url,
        formatId,
        title: videoInfo?.title ? `${videoInfo.title} (播放列表)` : null,
        thumbnail: videoInfo?.thumbnail || null,
      });
      await get().refreshTasks();
    } catch (e) {
      const error = e instanceof Error ? e.message : String(e);
      set({ parseError: error });
      throw new Error(error);
    }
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

  removeTask: async (taskId: string) => {
    await invoke("remove_task", { taskId });
    await get().refreshTasks();
  },

  refreshTasks: async () => {
    try {
      const tasks = await invoke<DownloadTask[]>("get_tasks");
      set({ tasks });
    } catch (e) {
      console.error("Failed to refresh tasks:", e);
    }
  },

  loadConfig: async () => {
    try {
      const config = await invoke<AppConfig>("get_config");
      set({ config });
    } catch (e) {
      console.error("Failed to load config:", e);
    }
  },

  saveConfig: async (config: AppConfig) => {
    try {
      await invoke("set_config", { config });
      set({ config });
    } catch (e) {
      console.error("Failed to save config:", e);
      throw e;
    }
  },

  setSelectedFormat: (format: string) => set({ selectedFormat: format }),

  clearVideoInfo: () => set({ videoInfo: null, parseError: null }),

  initProgressListener: async () => {
    const unlisten = await listen<DownloadProgress>(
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
                progress: progress.percent,
                speed: progress.speed,
                eta: progress.eta,
                status: progress.status,
                filepath: progress.filepath ?? task.filepath,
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
    return unlisten;
  },
}));
