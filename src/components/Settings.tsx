import { useEffect, useRef, useState } from "react";
import { FolderOpen, RefreshCw, Save, X } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { useDownloadStore, AppConfig } from "@/stores/downloadStore";

const MAX_VIDEO_FRAGMENTS = 32;

export function Settings({ onClose }: { onClose: () => void }) {
  const {
    appVersion,
    config,
    installAppUpdate,
    loadAppVersion,
    saveConfig,
    updateYtdlp,
  } = useDownloadStore();
  const [isSaving, setIsSaving] = useState(false);
  const [isUpdating, setIsUpdating] = useState(false);
  const [isAppUpdating, setIsAppUpdating] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [fragmentError, setFragmentError] = useState(false);
  const fragmentInput = useRef<HTMLInputElement>(null);
  const [fragmentDraft, setFragmentDraft] = useState<string | null>(null);
  const fragmentValue = fragmentDraft ?? String(config?.video_fragment_concurrency ?? 1);
  const [updateStatus, setUpdateStatus] = useState<string | null>(null);
  const [appUpdateStatus, setAppUpdateStatus] = useState<string | null>(null);
  const [appUpdateNotes, setAppUpdateNotes] = useState<string | null>(null);
  const [localConfig, setLocalConfig] = useState<AppConfig>(
    config || {
      download_path: "",
      max_concurrent: 3,
      video_fragment_concurrency: 1,
      default_format: "best",
      filename_template: "%(title)s.%(ext)s",
      proxy: "",
      preferred_browser: "",
      auto_update_ytdlp: true,
    }
  );

  useEffect(() => {
    let mounted = true;
    void loadAppVersion().catch((error) => {
      if (mounted) {
        setAppUpdateStatus(
          `无法读取当前版本：${
            error instanceof Error ? error.message : String(error)
          }`
        );
      }
    });
    return () => {
      mounted = false;
    };
  }, [loadAppVersion]);

  const handleChoosePath = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "选择下载目录",
    });
    if (selected) {
      setLocalConfig({ ...localConfig, download_path: selected as string });
    }
  };

  const handleSave = async () => {
    if (isSaving) return;
    const concurrency = Number(fragmentValue);
    if (!Number.isInteger(concurrency) || concurrency < 1 || concurrency > MAX_VIDEO_FRAGMENTS) {
      setFragmentError(true);
      fragmentInput.current?.focus();
      return;
    }
    setIsSaving(true);
    setSaveError(null);
    try {
      await saveConfig({ ...localConfig, video_fragment_concurrency: concurrency });
      onClose();
    } catch (error) {
      setSaveError(error instanceof Error ? error.message : String(error));
    } finally {
      setIsSaving(false);
    }
  };

  const handleUpdateYtdlp = async () => {
    if (isUpdating) return;
    setIsUpdating(true);
    setUpdateStatus(null);
    try {
      setUpdateStatus(await updateYtdlp());
    } catch (error) {
      setUpdateStatus(error instanceof Error ? error.message : String(error));
    } finally {
      setIsUpdating(false);
    }
  };

  const handleAppUpdate = async () => {
    if (isAppUpdating) return;
    setIsAppUpdating(true);
    setAppUpdateStatus(null);
    setAppUpdateNotes(null);
    try {
      const result = await installAppUpdate(setAppUpdateStatus);
      setAppUpdateStatus(result.message);
      if (result.status === "installed") {
        setAppUpdateNotes(result.notes);
      }
    } catch (error) {
      setAppUpdateStatus(error instanceof Error ? error.message : String(error));
    } finally {
      setIsAppUpdating(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <div className="flex max-h-[calc(100vh-2rem)] w-full max-w-md flex-col overflow-hidden rounded-lg border bg-card shadow-lg">
        <div className="flex shrink-0 items-center justify-between border-b px-6 py-4">
          <h2 className="text-lg font-semibold">设置</h2>
          <button
            onClick={onClose}
            className="rounded-md p-1 text-muted-foreground hover:bg-accent"
            aria-label="关闭设置"
            title="关闭设置"
          >
            <X size={18} />
          </button>
        </div>

        <div className="min-h-0 overflow-y-auto px-6 pb-6">
          <div className="space-y-4 pt-4">
            <div className="rounded-lg border bg-background p-3">
              <div className="flex items-center justify-between gap-3">
                <div className="min-w-0">
                  <h3 className="text-sm font-medium">应用更新</h3>
                  <p className="mt-1 text-xs text-muted-foreground">
                    当前版本 {appVersion ?? "读取中"}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => void handleAppUpdate()}
                  disabled={isAppUpdating}
                  className="flex h-8 shrink-0 items-center gap-1.5 rounded-md border px-3 text-xs font-medium hover:bg-accent disabled:cursor-not-allowed disabled:opacity-60"
                >
                  <RefreshCw
                    size={14}
                    className={isAppUpdating ? "animate-spin" : ""}
                  />
                  {isAppUpdating ? "更新中" : "检查更新"}
                </button>
              </div>
              {appUpdateStatus && (
                <p
                  className="mt-2 text-xs text-muted-foreground"
                  aria-live="polite"
                >
                  {appUpdateStatus}
                </p>
              )}
              {appUpdateNotes && (
                <div className="mt-2 border-t pt-2 text-xs">
                  <p className="font-medium">更新说明</p>
                  <p className="mt-1 whitespace-pre-wrap text-muted-foreground">
                    {appUpdateNotes}
                  </p>
                </div>
              )}
            </div>

            {/* Download path */}
            <div>
              <label className="mb-1.5 block text-sm font-medium">
                下载目录
              </label>
              <div className="flex gap-2">
                <input
                  type="text"
                  value={localConfig.download_path}
                  onChange={(e) =>
                    setLocalConfig({
                      ...localConfig,
                      download_path: e.target.value,
                    })
                  }
                  className="flex-1 rounded-lg border bg-background px-3 py-2 text-sm outline-none focus:border-primary focus:ring-2 focus:ring-primary/20"
                  placeholder="选择下载目录..."
                />
                <button
                  onClick={handleChoosePath}
                  className="rounded-lg border px-3 py-2 text-sm hover:bg-accent"
                  title="浏览文件夹"
                >
                  <FolderOpen size={16} />
                </button>
              </div>
            </div>

            {/* Max concurrent */}
            <div>
              <label className="mb-1.5 block text-sm font-medium">
                最大同时下载数
              </label>
              <input
                type="number"
                min={1}
                max={10}
                value={localConfig.max_concurrent}
                onChange={(e) =>
                  setLocalConfig({
                    ...localConfig,
                    max_concurrent: parseInt(e.target.value) || 3,
                  })
                }
                className="w-full rounded-lg border bg-background px-3 py-2 text-sm outline-none focus:border-primary focus:ring-2 focus:ring-primary/20"
              />
            </div>

            <div>
              <label htmlFor="video-fragment-concurrency" className="mb-1.5 block text-sm font-medium">
                视频分片并行数
              </label>
              <input
                ref={fragmentInput}
                id="video-fragment-concurrency"
                name="video_fragment_concurrency"
                type="number"
                inputMode="numeric"
                autoComplete="off"
                min={1}
                max={MAX_VIDEO_FRAGMENTS}
                step={1}
                value={fragmentValue}
                onChange={(event) => {
                  setFragmentDraft(event.target.value);
                  setFragmentError(false);
                }}
                aria-describedby={fragmentError ? "video-fragment-help video-fragment-error" : "video-fragment-help"}
                aria-invalid={fragmentError}
                className="w-full rounded-lg border bg-background px-3 py-2 text-sm tabular-nums focus-visible:border-primary focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring aria-invalid:border-destructive"
              />
              <p id="video-fragment-help" className="mt-1 text-xs text-muted-foreground">
                适用于 DASH 和原生 HLS。可填 1–{MAX_VIDEO_FRAGMENTS}，1 为单路下载。
              </p>
              {fragmentError && (
                <p id="video-fragment-error" role="alert" className="mt-1 text-xs text-destructive">
                  请输入 1 到 {MAX_VIDEO_FRAGMENTS} 之间的整数。
                </p>
              )}
            </div>

            {/* Filename template */}
            <div>
              <label className="mb-1.5 block text-sm font-medium">
                文件名模板
              </label>
              <input
                type="text"
                value={localConfig.filename_template}
                onChange={(e) =>
                  setLocalConfig({
                    ...localConfig,
                    filename_template: e.target.value,
                  })
                }
                className="w-full rounded-lg border bg-background px-3 py-2 text-sm outline-none focus:border-primary focus:ring-2 focus:ring-primary/20"
              />
              <p className="mt-1 text-xs text-muted-foreground">
                可用变量: %(title)s, %(ext)s, %(uploader)s, %(id)s
              </p>
            </div>

            {/* Default format */}
            <div>
              <label className="mb-1.5 block text-sm font-medium">
                默认格式
              </label>
              <select
                value={localConfig.default_format}
                onChange={(e) =>
                  setLocalConfig({
                    ...localConfig,
                    default_format: e.target.value,
                  })
                }
                className="w-full rounded-lg border bg-background px-3 py-2 text-sm outline-none focus:border-primary focus:ring-2 focus:ring-primary/20"
              >
                <option value="best">最佳质量</option>
                <option value="bestvideo+bestaudio">最佳视频+音频</option>
                <option value="bestaudio">仅音频</option>
                <option value="worst">最小文件</option>
              </select>
            </div>

            <div>
              <label className="mb-1.5 block text-sm font-medium">
                浏览器登录状态
              </label>
              <select
                value={localConfig.preferred_browser}
                onChange={(event) =>
                  setLocalConfig({
                    ...localConfig,
                    preferred_browser: event.target.value,
                  })
                }
                className="w-full rounded-lg border bg-background px-3 py-2 text-sm outline-none focus:border-primary focus:ring-2 focus:ring-primary/20"
              >
                <option value="">需要时询问</option>
                <option value="chrome">Chrome</option>
                <option value="edge">Edge</option>
                <option value="firefox">Firefox</option>
              </select>
            </div>

            <div className="flex items-center justify-between gap-3">
              <label className="flex items-center gap-2 text-sm font-medium">
                <input
                  type="checkbox"
                  checked={localConfig.auto_update_ytdlp}
                  onChange={(event) =>
                    setLocalConfig({
                      ...localConfig,
                      auto_update_ytdlp: event.target.checked,
                    })
                  }
                  className="h-4 w-4 accent-primary"
                />
                自动更新下载引擎
              </label>
              <button
                type="button"
                onClick={() => void handleUpdateYtdlp()}
                disabled={isUpdating}
                className="flex h-8 items-center gap-1.5 rounded-md border px-3 text-xs font-medium hover:bg-accent disabled:cursor-not-allowed disabled:opacity-60"
              >
                <RefreshCw
                  size={14}
                  className={isUpdating ? "animate-spin" : ""}
                />
                检查更新
              </button>
            </div>

            {updateStatus && (
              <p className="text-xs text-muted-foreground">{updateStatus}</p>
            )}

            {/* Proxy */}
            <div>
              <label className="mb-1.5 block text-sm font-medium">
                代理设置
              </label>
              <input
                type="text"
                value={localConfig.proxy}
                onChange={(e) =>
                  setLocalConfig({ ...localConfig, proxy: e.target.value })
                }
                className="w-full rounded-lg border bg-background px-3 py-2 text-sm outline-none focus:border-primary focus:ring-2 focus:ring-primary/20"
                placeholder="例如: http://127.0.0.1:7890"
              />
              <p className="mt-1 text-xs text-muted-foreground">
                访问 YouTube、X、Instagram
                等需要代理的网站时填写，留空则不使用代理
              </p>
            </div>
          </div>

          {saveError && (
            <p className="mt-4 text-sm text-destructive">{saveError}</p>
          )}

          <button
            onClick={handleSave}
            disabled={isSaving}
            className="mt-6 flex w-full items-center justify-center gap-2 rounded-lg bg-primary py-2.5 text-sm font-medium text-primary-foreground hover:bg-primary/90 disabled:cursor-not-allowed disabled:opacity-60"
          >
            <Save size={16} />
            {isSaving ? "保存中..." : "保存设置"}
          </button>
        </div>
      </div>
    </div>
  );
}
