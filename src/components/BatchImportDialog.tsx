import { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  FileText,
  Film,
  ListPlus,
  Loader2,
  Music,
  ShieldCheck,
  X,
} from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { extractAllUrls } from "@/lib/clipboard";
import { findDuplicateCompletedTask } from "@/lib/duplicateCheck";
import { DEFAULT_MEDIA_DOWNLOAD_OPTIONS } from "@/lib/mediaOptions";
import {
  type MediaDownloadOptions,
  useDownloadStore,
} from "@/stores/downloadStore";
import { cn } from "@/lib/utils";

type BatchMediaPreset = "default" | "mp4" | "mp3";

export function BatchImportDialog({
  onSwitchTab,
}: {
  onSwitchTab?: (tab: "downloads" | "files") => void;
}) {
  const {
    pendingBatchImport,
    closeBatchImport,
    tasks,
    readTextFileUrls,
    startMultiUrlDownload,
  } = useDownloadStore();

  const [rawText, setRawText] = useState("");
  const [mode, setMode] = useState<"media" | "file">("media");
  const [mediaPreset, setMediaPreset] = useState<BatchMediaPreset>("default");
  const [skipDuplicates, setSkipDuplicates] = useState(true);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [partialNotice, setPartialNotice] = useState<string | null>(null);

  useEffect(() => {
    if (!pendingBatchImport) return;
    setRawText(pendingBatchImport.urls.join("\n"));
    setMode(pendingBatchImport.mode);
    setMediaPreset("default");
    setSkipDuplicates(true);
    setError(null);
    setPartialNotice(null);
  }, [pendingBatchImport]);

  const extractedUrls = useMemo(() => extractAllUrls(rawText), [rawText]);
  const duplicateSet = useMemo(() => {
    const duplicates = new Set<string>();
    for (const url of extractedUrls) {
      if (findDuplicateCompletedTask(tasks, url)) {
        duplicates.add(url);
      }
    }
    return duplicates;
  }, [extractedUrls, tasks]);

  const targetUrls = useMemo(
    () =>
      skipDuplicates
        ? extractedUrls.filter((url) => !duplicateSet.has(url))
        : extractedUrls,
    [duplicateSet, extractedUrls, skipDuplicates]
  );

  if (!pendingBatchImport) return null;

  const handleImportTextFile = async () => {
    setError(null);
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        filters: [{ name: "链接清单文本", extensions: ["txt"] }],
      });
      if (typeof selected !== "string") return;
      const urls = await readTextFileUrls(selected);
      const merged = extractAllUrls([rawText, ...urls].join("\n"));
      setRawText(merged.join("\n"));
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    }
  };

  const handleStart = async () => {
    if (isSubmitting || targetUrls.length === 0) return;
    setIsSubmitting(true);
    setError(null);
    setPartialNotice(null);
    try {
      const options: MediaDownloadOptions =
        mediaPreset === "mp4"
          ? { ...DEFAULT_MEDIA_DOWNLOAD_OPTIONS, prefer_compatible_mp4: true }
          : mediaPreset === "mp3"
            ? { ...DEFAULT_MEDIA_DOWNLOAD_OPTIONS, audio_format: "mp3" }
            : { ...DEFAULT_MEDIA_DOWNLOAD_OPTIONS };

      const result = await startMultiUrlDownload(targetUrls.slice(0, 50), mode, options);
      const hasMagnetOnly =
        mode === "file" ||
        targetUrls.every((url) => url.toLowerCase().startsWith("magnet:"));
      onSwitchTab?.(hasMagnetOnly ? "files" : "downloads");

      if (result.failed.length > 0) {
        setPartialNotice(
          `已创建 ${result.started} 个任务，${result.failed.length} 条链接失败：${result.failed[0]}`
        );
      } else {
        closeBatchImport();
      }
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setIsSubmitting(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4 backdrop-blur-[2px]"
      role="dialog"
      aria-modal="true"
      aria-labelledby="batch-import-title"
      onClick={(event) => {
        if (event.target === event.currentTarget && !isSubmitting) {
          closeBatchImport();
        }
      }}
    >
      <div className="w-full max-w-lg rounded-2xl border bg-card p-5 shadow-xl">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-primary/10 text-primary">
              <ListPlus size={18} />
            </div>
            <div>
              <h2 id="batch-import-title" className="text-sm font-semibold text-foreground">
                批量导入链接
              </h2>
              <p className="text-xs text-muted-foreground">
                每行粘贴一条链接，或导入 .txt 链接清单（单次最多 50 条）
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={closeBatchImport}
            disabled={isSubmitting}
            aria-label="关闭"
            className="flex h-7 w-7 items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground disabled:opacity-40"
          >
            <X size={15} />
          </button>
        </div>

        <div className="mt-4 flex flex-wrap items-center justify-between gap-2">
          <div
            role="group"
            aria-label="下载类型"
            className="flex items-center gap-0.5 rounded-[9px] bg-secondary p-[2px]"
          >
            <button
              type="button"
              onClick={() => setMode("media")}
              className={cn(
                "rounded-[7px] px-2.5 py-1 text-xs transition-colors",
                mode === "media"
                  ? "bg-card font-medium text-foreground shadow-[0_1px_2px_rgba(31,29,26,0.08)]"
                  : "text-muted-foreground hover:text-foreground"
              )}
            >
              视频 / 图片媒体
            </button>
            <button
              type="button"
              onClick={() => setMode("file")}
              className={cn(
                "rounded-[7px] px-2.5 py-1 text-xs transition-colors",
                mode === "file"
                  ? "bg-card font-medium text-foreground shadow-[0_1px_2px_rgba(31,29,26,0.08)]"
                  : "text-muted-foreground hover:text-foreground"
              )}
            >
              直链文件 / 磁力
            </button>
          </div>

          <button
            type="button"
            onClick={() => void handleImportTextFile()}
            disabled={isSubmitting}
            className="inline-flex h-8 items-center gap-1.5 rounded-lg border bg-background/60 px-2.5 text-xs font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground disabled:opacity-50"
          >
            <FileText size={13} />
            导入 .txt 文件
          </button>
        </div>

        <textarea
          value={rawText}
          onChange={(event) => {
            setRawText(event.target.value);
            setError(null);
            setPartialNotice(null);
          }}
          rows={6}
          placeholder={"https://www.youtube.com/watch?v=...\nhttps://www.bilibili.com/video/...\nhttps://x.com/.../status/..."}
          className="mt-3 w-full resize-none rounded-xl border border-input bg-background/60 p-3 font-mono text-xs leading-relaxed text-foreground outline-none transition-colors placeholder:text-muted-foreground/60 focus:border-primary/65 focus:bg-card focus:ring-2 focus:ring-primary/15"
        />

        {mode === "media" && (
          <div className="mt-3 flex flex-wrap items-center gap-2">
            <span className="text-xs text-muted-foreground">输出偏好：</span>
            {(
              [
                { value: "default", label: "默认画质", icon: Film },
                { value: "mp4", label: "兼容性 MP4", icon: ShieldCheck },
                { value: "mp3", label: "提取 MP3", icon: Music },
              ] as const
            ).map((item) => {
              const Icon = item.icon;
              return (
                <button
                  key={item.value}
                  type="button"
                  onClick={() => setMediaPreset(item.value)}
                  className={cn(
                    "inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-xs transition-colors",
                    mediaPreset === item.value
                      ? "border-primary bg-primary/10 font-medium text-primary"
                      : "border-border bg-background/60 text-muted-foreground hover:text-foreground"
                  )}
                >
                  <Icon size={12} />
                  {item.label}
                </button>
              );
            })}
          </div>
        )}

        <div className="mt-3 flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
          <span>
            识别到{" "}
            <strong className="font-medium text-foreground tabular-nums">
              {extractedUrls.length}
            </strong>{" "}
            条有效链接
            {extractedUrls.length > 50 && "（将取前 50 条）"}
          </span>

          {duplicateSet.size > 0 && (
            <label className="inline-flex cursor-pointer items-center gap-1.5 text-warning">
              <input
                type="checkbox"
                checked={skipDuplicates}
                onChange={(event) => setSkipDuplicates(event.target.checked)}
                className="h-3.5 w-3.5 rounded accent-primary"
              />
              跳过 {duplicateSet.size} 条已下载链接
            </label>
          )}
        </div>

        {error && (
          <p className="mt-2.5 flex items-center gap-1.5 text-xs text-destructive" role="alert">
            <AlertTriangle size={13} className="shrink-0" />
            <span>{error}</span>
          </p>
        )}

        {partialNotice && (
          <p className="mt-2.5 rounded-lg border border-warning/30 bg-warning/10 px-3 py-2 text-xs text-warning">
            {partialNotice}
          </p>
        )}

        <div className="mt-4 flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={closeBatchImport}
            disabled={isSubmitting}
            className="h-9 rounded-xl border px-3.5 text-xs font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground disabled:opacity-50"
          >
            取消
          </button>
          <button
            type="button"
            onClick={() => void handleStart()}
            disabled={isSubmitting || targetUrls.length === 0}
            className="inline-flex h-9 items-center gap-1.5 rounded-xl bg-primary px-4 text-xs font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:cursor-not-allowed disabled:opacity-50"
          >
            {isSubmitting ? (
              <Loader2 size={14} className="animate-spin" />
            ) : (
              <ListPlus size={14} />
            )}
            {isSubmitting
              ? "正在创建任务..."
              : `开始批量下载 (${Math.min(targetUrls.length, 50)} 条)`}
          </button>
        </div>
      </div>
    </div>
  );
}
