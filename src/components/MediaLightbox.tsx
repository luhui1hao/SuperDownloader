import { useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  CheckCircle2,
  Film,
  Image as ImageIcon,
  Loader2,
  Minimize2,
  Sparkles,
  Subtitles,
  X,
} from "lucide-react";
import {
  useDownloadStore,
  type DownloadTask,
  type MediaToolAction,
} from "@/stores/downloadStore";

interface MediaLightboxProps {
  task: DownloadTask;
  onClose: () => void;
}

function isImagePath(filepath: string): boolean {
  return /\.(jpg|jpeg|png|webp|gif|avif|bmp)$/i.test(filepath);
}

function isVideoPath(filepath: string): boolean {
  return /\.(mp4|mov|mkv|webm|m4v|ts)$/i.test(filepath);
}

function isBilibiliLink(url: string): boolean {
  return /bilibili\.com|b23\.tv/i.test(url);
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function MediaLightbox({ task, onClose }: MediaLightboxProps) {
  const { runMediaTool, downloadBilibiliDanmaku, revealDownload } = useDownloadStore();
  const [runningAction, setRunningAction] = useState<string | null>(null);
  const [resultMsg, setResultMsg] = useState<{ kind: "ok" | "err"; text: string; path?: string } | null>(
    null
  );

  const filepath = task.filepath ?? "";
  const assetUrl = filepath ? convertFileSrc(filepath) : "";
  const isImage = Boolean(filepath && isImagePath(filepath));
  const isVideo = Boolean(filepath && isVideoPath(filepath));

  const handleTool = async (action: MediaToolAction, label: string) => {
    if (!filepath || runningAction) return;
    setRunningAction(action);
    setResultMsg(null);
    try {
      const res = await runMediaTool(filepath, action);
      setResultMsg({
        kind: "ok",
        text: `${label}完成（${formatBytes(res.size_bytes)}）`,
        path: res.output_path,
      });
    } catch (error) {
      setResultMsg({
        kind: "err",
        text: error instanceof Error ? error.message : String(error),
      });
    } finally {
      setRunningAction(null);
    }
  };

  const handleDanmaku = async () => {
    if (!filepath || runningAction) return;
    setRunningAction("danmaku");
    setResultMsg(null);
    try {
      const assPath = await downloadBilibiliDanmaku(task.url, filepath);
      setResultMsg({
        kind: "ok",
        text: "B 站弹幕已转换为 ASS 字幕并保存",
        path: assPath,
      });
    } catch (error) {
      setResultMsg({
        kind: "err",
        text: error instanceof Error ? error.message : String(error),
      });
    } finally {
      setRunningAction(null);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        className="flex max-h-[90vh] w-full max-w-3xl flex-col overflow-hidden rounded-2xl border bg-card shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between gap-3 border-b px-4 py-3">
          <div className="min-w-0">
            <h3 className="truncate text-sm font-semibold text-foreground">{task.title}</h3>
            <p className="truncate text-[11px] text-muted-foreground">{filepath}</p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1.5 text-muted-foreground hover:bg-accent hover:text-foreground"
            aria-label="关闭预览"
          >
            <X size={16} />
          </button>
        </div>

        <div className="flex min-h-[260px] flex-1 items-center justify-center overflow-auto bg-black/90 p-3">
          {isImage && assetUrl ? (
            <img
              src={assetUrl}
              alt={task.title}
              className="max-h-[55vh] max-w-full rounded-lg object-contain"
            />
          ) : isVideo && assetUrl ? (
            <video
              src={assetUrl}
              controls
              playsInline
              className="max-h-[55vh] max-w-full rounded-lg"
            />
          ) : (
            <div className="py-12 text-center text-xs text-white/70">
              当前文件格式暂不支持内置播放，可使用下方工具或系统默认程序打开
            </div>
          )}
        </div>

        {isVideo && (
          <div className="border-t bg-muted/20 px-4 py-3">
            <div className="mb-2 flex items-center gap-1.5 text-xs font-medium text-foreground">
              <Sparkles size={13} className="text-primary" />
              FFmpeg 本地快捷工具箱
            </div>
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                disabled={Boolean(runningAction)}
                onClick={() => void handleTool("compatible_mp4", "高兼容 MP4 转码")}
                className="inline-flex items-center gap-1.5 rounded-lg border bg-card px-2.5 py-1.5 text-xs font-medium text-foreground hover:bg-accent disabled:opacity-50"
              >
                {runningAction === "compatible_mp4" ? (
                  <Loader2 size={13} className="animate-spin" />
                ) : (
                  <Film size={13} />
                )}
                转高兼容 H.264 MP4
              </button>
              <button
                type="button"
                disabled={Boolean(runningAction)}
                onClick={() => void handleTool("to_gif", "GIF 动图转换")}
                className="inline-flex items-center gap-1.5 rounded-lg border bg-card px-2.5 py-1.5 text-xs font-medium text-foreground hover:bg-accent disabled:opacity-50"
              >
                {runningAction === "to_gif" ? (
                  <Loader2 size={13} className="animate-spin" />
                ) : (
                  <Sparkles size={13} />
                )}
                转为 GIF 动图
              </button>
              <button
                type="button"
                disabled={Boolean(runningAction)}
                onClick={() => void handleTool("extract_cover", "封面帧提取")}
                className="inline-flex items-center gap-1.5 rounded-lg border bg-card px-2.5 py-1.5 text-xs font-medium text-foreground hover:bg-accent disabled:opacity-50"
              >
                {runningAction === "extract_cover" ? (
                  <Loader2 size={13} className="animate-spin" />
                ) : (
                  <ImageIcon size={13} />
                )}
                提取封面原图
              </button>
              <button
                type="button"
                disabled={Boolean(runningAction)}
                onClick={() => void handleTool("compress_video", "视频压缩")}
                className="inline-flex items-center gap-1.5 rounded-lg border bg-card px-2.5 py-1.5 text-xs font-medium text-foreground hover:bg-accent disabled:opacity-50"
              >
                {runningAction === "compress_video" ? (
                  <Loader2 size={13} className="animate-spin" />
                ) : (
                  <Minimize2 size={13} />
                )}
                压缩体积 (CRF 28)
              </button>
              {isBilibiliLink(task.url) && (
                <button
                  type="button"
                  disabled={Boolean(runningAction)}
                  onClick={() => void handleDanmaku()}
                  className="inline-flex items-center gap-1.5 rounded-lg border bg-card px-2.5 py-1.5 text-xs font-medium text-foreground hover:bg-accent disabled:opacity-50"
                >
                  {runningAction === "danmaku" ? (
                    <Loader2 size={13} className="animate-spin" />
                  ) : (
                    <Subtitles size={13} />
                  )}
                  下载弹幕转 ASS
                </button>
              )}
            </div>

            {resultMsg && (
              <div
                className={`mt-2.5 flex items-center justify-between gap-2 rounded-lg px-3 py-2 text-xs ${
                  resultMsg.kind === "ok"
                    ? "bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
                    : "bg-destructive/10 text-destructive"
                }`}
              >
                <span className="flex items-center gap-1.5 truncate">
                  {resultMsg.kind === "ok" && <CheckCircle2 size={14} />}
                  {resultMsg.text}
                </span>
                {resultMsg.path && (
                  <button
                    type="button"
                    onClick={() => void revealDownload(task.id)}
                    className="shrink-0 underline underline-offset-2"
                  >
                    定位目录
                  </button>
                )}
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
