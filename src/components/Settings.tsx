import { useState } from "react";
import { FolderOpen, Save, X } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { useDownloadStore, AppConfig } from "@/stores/downloadStore";

export function Settings({ onClose }: { onClose: () => void }) {
  const { config, saveConfig } = useDownloadStore();
  const [isSaving, setIsSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [localConfig, setLocalConfig] = useState<AppConfig>(
    config || {
      download_path: "",
      max_concurrent: 3,
      default_format: "best",
      filename_template: "%(title)s.%(ext)s",
      proxy: "",
    }
  );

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
    setIsSaving(true);
    setSaveError(null);
    try {
      await saveConfig(localConfig);
      onClose();
    } catch (error) {
      setSaveError(error instanceof Error ? error.message : String(error));
    } finally {
      setIsSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <div className="w-full max-w-md rounded-xl border bg-card p-6 shadow-lg">
        <div className="flex items-center justify-between">
          <h2 className="text-lg font-semibold">设置</h2>
          <button
            onClick={onClose}
            className="rounded-md p-1 text-muted-foreground hover:bg-accent"
          >
            <X size={18} />
          </button>
        </div>

        <div className="mt-4 space-y-4">
          {/* Download path */}
          <div>
            <label className="mb-1.5 block text-sm font-medium">下载目录</label>
            <div className="flex gap-2">
              <input
                type="text"
                value={localConfig.download_path}
                onChange={(e) =>
                  setLocalConfig({ ...localConfig, download_path: e.target.value })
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
            <label className="mb-1.5 block text-sm font-medium">默认格式</label>
            <select
              value={localConfig.default_format}
              onChange={(e) =>
                setLocalConfig({ ...localConfig, default_format: e.target.value })
              }
              className="w-full rounded-lg border bg-background px-3 py-2 text-sm outline-none focus:border-primary focus:ring-2 focus:ring-primary/20"
            >
              <option value="best">最佳质量</option>
              <option value="bestvideo+bestaudio">最佳视频+音频</option>
              <option value="bestaudio">仅音频</option>
              <option value="worst">最小文件</option>
            </select>
          </div>

          {/* Proxy */}
          <div>
            <label className="mb-1.5 block text-sm font-medium">代理设置</label>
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
              访问 YouTube、X、Instagram 等需要代理的网站时填写，留空则不使用代理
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
  );
}
