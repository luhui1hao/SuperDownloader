import { describe, expect, it } from "vitest";
import {
  createSettingsDraft,
  formatEngineUpdateError,
  formatEngineUpdateSuccess,
  getDirtyCategories,
  getErrorCategories,
  getFirstErrorField,
  insertTemplateVariable,
  previewFilenameTemplate,
  validateSettingsDraft,
} from "./settings";
import type { AppConfig } from "@/stores/downloadStore";

const baseConfig: AppConfig = {
  download_path: "/Users/demo/Downloads/SuperDownloader",
  max_concurrent: 3,
  file_download_concurrency: 4,
  video_fragment_concurrency: 4,
  default_format: "best",
  filename_template: "%(title)s.%(ext)s",
  proxy: "",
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
  proxy_rules: [],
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

describe("settings helpers", () => {
  it("validates a clean draft and normalizes trimmed fields", () => {
    const draft = createSettingsDraft({
      ...baseConfig,
      download_path: "  /tmp/downloads  ",
      proxy: " http://127.0.0.1:7890 ",
    });

    const result = validateSettingsDraft(draft);
    expect(result.errors).toEqual({});
    expect(result.resolvedConfig).toEqual({
      ...baseConfig,
      download_path: "/tmp/downloads",
      proxy: "http://127.0.0.1:7890",
    });
  });

  it("rejects out-of-range concurrency values and maps them to categories", () => {
    const draft = createSettingsDraft(baseConfig);
    draft.maxConcurrentText = "12";
    draft.fileConcurrencyText = "17";
    draft.fragmentConcurrencyText = "0";

    const result = validateSettingsDraft(draft);
    expect(result.resolvedConfig).toBeNull();
    expect(result.errors.max_concurrent).toBeTruthy();
    expect(result.errors.file_download_concurrency).toBeTruthy();
    expect(result.errors.video_fragment_concurrency).toBeTruthy();
    expect(getErrorCategories(result.errors)).toEqual(new Set(["performance"]));
    expect(getFirstErrorField(result.errors)).toEqual({
      category: "performance",
      field: "max_concurrent",
    });
  });

  it("rejects empty download path and filename template", () => {
    const draft = createSettingsDraft({
      ...baseConfig,
      download_path: "   ",
      filename_template: "",
    });

    const result = validateSettingsDraft(draft);
    expect(result.resolvedConfig).toBeNull();
    expect(result.errors.download_path).toBeTruthy();
    expect(result.errors.filename_template).toBeTruthy();
    expect(getErrorCategories(result.errors)).toEqual(new Set(["storage"]));
    expect(getFirstErrorField(result.errors)).toEqual({
      category: "storage",
      field: "download_path",
    });
  });

  it("tracks dirty categories accurately", () => {
    const draft = createSettingsDraft(baseConfig);
    expect(getDirtyCategories(draft, baseConfig).size).toBe(0);

    draft.config.proxy = "http://127.0.0.1:7890";
    draft.config.auto_update_ytdlp = false;
    draft.config.organize_mode = "site_uploader";
    draft.config.theme = "dark";
    draft.speedLimitText = "5120";
    expect(getDirtyCategories(draft, baseConfig)).toEqual(
      new Set(["appearance", "storage", "performance", "network", "updates"])
    );
  });

  it("rejects out-of-range speed limit values", () => {
    const draft = createSettingsDraft(baseConfig);
    draft.speedLimitText = "1000001";
    const result = validateSettingsDraft(draft);
    expect(result.resolvedConfig).toBeNull();
    expect(result.errors.speed_limit_kbps).toBeTruthy();
    expect(getErrorCategories(result.errors)).toEqual(new Set(["performance"]));
  });

  it("renders a readable filename preview and inserts variables cleanly", () => {
    expect(previewFilenameTemplate("%(uploader)s - %(title)s [%(id)s].%(ext)s")).toBe(
      "创作者 - 示例视频 [dQw4w9WgXcQ].mp4"
    );
    expect(insertTemplateVariable("%(title)s.%(ext)s", "%(uploader)s")).toBe(
      "%(title)s - %(uploader)s.%(ext)s"
    );
    expect(insertTemplateVariable("%(title)s", "%(ext)s")).toBe("%(title)s.%(ext)s");
  });

  it("formats yt-dlp update outputs into clear Chinese statuses", () => {
    expect(
      formatEngineUpdateSuccess(
        "Latest version: stable@2026.11.23 from yt-dlp/yt-dlp\nyt-dlp is up to date (stable@2026.11.23 from yt-dlp/yt-dlp)"
      )
    ).toEqual({
      kind: "success",
      title: "当前已是最新版本（2026.11.23）",
    });

    expect(
      formatEngineUpdateSuccess(
        "Current version: stable@2026.07.04 from yt-dlp/yt-dlp\nLatest version: stable@2026.11.23 from yt-dlp/yt-dlp\nUpdated yt-dlp to stable@2026.11.23 from yt-dlp/yt-dlp"
      )
    ).toEqual({
      kind: "success",
      title: "下载引擎已更新（2026.07.04 → 2026.11.23）",
    });

    expect(formatEngineUpdateSuccess("2026.11.23")).toEqual({
      kind: "success",
      title: "下载引擎已就绪（当前版本 2026.11.23）",
    });

    expect(
      formatEngineUpdateError(
        "ERROR: You installed yt-dlp with pip or using the wheel from PyPi; Use that to update"
      )
    ).toMatchObject({
      kind: "error",
      title: "当前使用的 yt-dlp 由系统包管理器安装，不支持应用内自更新",
    });

    expect(
      formatEngineUpdateError(
        "ERROR: Unable to obtain version info (URLError: timed out)"
      )
    ).toMatchObject({
      kind: "error",
      title: "引擎更新失败：无法连接更新服务器",
    });
  });
});
