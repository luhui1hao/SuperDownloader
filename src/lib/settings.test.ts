import { describe, expect, it } from "vitest";
import {
  createSettingsDraft,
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
    expect(getDirtyCategories(draft, baseConfig)).toEqual(
      new Set(["network", "updates"])
    );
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
});
