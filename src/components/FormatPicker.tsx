import { useState } from "react";
import {
  ChevronDown,
  ChevronUp,
  Download,
  Images,
  ListVideo,
  Loader2,
  SlidersHorizontal,
} from "lucide-react";
import { useDownloadStore } from "@/stores/downloadStore";
import { detectPlatform } from "@/lib/platform";
import { formatBytes } from "@/lib/utils";
import { cn } from "@/lib/utils";

export function FormatPicker() {
  const [pendingAction, setPendingAction] = useState<"single" | "playlist" | null>(null);
  const [showAdvanced, setShowAdvanced] = useState(false);
  const {
    videoInfo,
    selectedFormat,
    setSelectedFormat,
    startDownload,
    startBatchDownload,
    startImageDownload,
    clearVideoInfo,
  } = useDownloadStore();

  if (!videoInfo) return null;

  const platform = detectPlatform(videoInfo.webpage_url);
  const isImage = videoInfo.media_type === "Image";
  const imageCount = videoInfo.playlist_count || 1;
  const currentImage = Math.min(videoInfo.current_index || 1, imageCount);
  const combinedFormats = videoInfo.formats.filter(
    (format) => format.vcodec !== "none" && format.acodec !== "none"
  );
  const videoOnlyFormats = videoInfo.formats.filter(
    (format) => format.vcodec !== "none" && format.acodec === "none"
  );
  const audioOnlyFormats = videoInfo.formats.filter(
    (format) => format.vcodec === "none" && format.acodec !== "none"
  );
  const sortByHeight = (
    a: { height: number | null },
    b: { height: number | null }
  ) => (b.height || 0) - (a.height || 0);
  const formatLabel = (format: {
    height: number | null;
    ext: string;
    filesize: number | null;
    format_note: string | null;
  }) => {
    const quality = format.height
      ? `${format.height}p`
      : format.format_note || "未知";
    const size = format.filesize ? ` (${formatBytes(format.filesize)})` : "";
    return `${quality} .${format.ext}${size}`;
  };

  const runDownload = async (playlist: boolean) => {
    if (pendingAction) return;
    setPendingAction(playlist ? "playlist" : "single");
    try {
      if (isImage) {
        await startImageDownload(playlist);
      } else if (playlist) {
        await startBatchDownload(
          videoInfo.playlist_url || videoInfo.webpage_url,
          selectedFormat
        );
      } else {
        await startDownload(videoInfo.webpage_url, selectedFormat);
      }
      clearVideoInfo();
    } catch {
      // The store keeps the error visible below the URL input.
    } finally {
      setPendingAction(null);
    }
  };

  const primaryLabel = isImage
    ? imageCount > 1
      ? "下载当前图片"
      : "下载图片"
    : selectedFormat === "best" || selectedFormat === "bestvideo+bestaudio"
      ? "下载最高画质"
      : "下载所选格式";

  return (
    <div className="rounded-2xl border bg-card p-4">
      <div className="flex items-start gap-3">
        <div className="flex min-w-0 items-start gap-3">
          {videoInfo.thumbnail && (
            <img
              src={videoInfo.thumbnail}
              alt=""
              referrerPolicy="no-referrer"
              className="h-16 w-28 shrink-0 rounded-md object-cover"
            />
          )}
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <span
                className="rounded px-1.5 py-0.5 text-xs font-medium text-white"
                style={{ backgroundColor: platform.color }}
              >
                {platform.icon} {platform.name}
              </span>
              {isImage && (
                <span className="rounded bg-secondary px-1.5 py-0.5 text-xs text-secondary-foreground">
                  {imageCount > 1 ? `图片集 (${imageCount} 张)` : "图片"}
                </span>
              )}
              {!isImage && videoInfo.is_playlist && (
                <span className="rounded bg-secondary px-1.5 py-0.5 text-xs text-secondary-foreground">
                  播放列表 ({videoInfo.playlist_count || "多"} 项)
                </span>
              )}
            </div>
            <h3 className="mt-1 line-clamp-2 text-sm font-medium">
              {videoInfo.is_playlist
                ? videoInfo.playlist_title || videoInfo.title
                : videoInfo.title}
            </h3>
            {isImage && imageCount > 1 && (
              <p className="mt-0.5 truncate text-xs text-muted-foreground">
                当前第 {currentImage} 张，共 {imageCount} 张
              </p>
            )}
            {!isImage && videoInfo.is_playlist &&
              videoInfo.playlist_title &&
              videoInfo.playlist_title !== videoInfo.title && (
                <p className="mt-0.5 truncate text-xs text-muted-foreground">
                  当前视频: {videoInfo.title}
                </p>
              )}
            {videoInfo.uploader && (
              <p className="mt-0.5 text-xs text-muted-foreground">
                {videoInfo.uploader}
                {videoInfo.duration &&
                  ` · ${Math.floor(videoInfo.duration / 60)}:${String(
                    Math.floor(videoInfo.duration % 60)
                  ).padStart(2, "0")}`}
              </p>
            )}
          </div>
        </div>
      </div>

      <div className="mt-4 flex flex-col gap-2 sm:flex-row">
        <button
          type="button"
          onClick={() => void runDownload(false)}
          disabled={pendingAction !== null}
          className="flex h-11 flex-1 items-center justify-center gap-2 rounded-xl bg-primary px-4 text-sm font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:cursor-not-allowed disabled:opacity-60"
        >
          {pendingAction === "single" ? (
            <Loader2 size={16} className="animate-spin" />
          ) : (
            <Download size={16} />
          )}
          {pendingAction === "single" ? "正在创建任务..." : primaryLabel}
        </button>

        {((isImage && imageCount > 1) || (!isImage && videoInfo.is_playlist)) && (
          <button
            type="button"
            onClick={() => void runDownload(true)}
            disabled={pendingAction !== null}
            className="flex h-11 items-center justify-center gap-2 rounded-xl border bg-background/60 px-4 text-sm font-medium transition-colors hover:bg-secondary disabled:cursor-not-allowed disabled:opacity-60"
          >
            {pendingAction === "playlist" ? (
              <Loader2 size={16} className="animate-spin" />
            ) : (
              isImage ? <Images size={16} /> : <ListVideo size={16} />
            )}
            {pendingAction === "playlist"
              ? "正在解析列表..."
              : isImage
                ? `下载全部图片 (${imageCount} 张)`
                : videoInfo.playlist_count
                  ? `下载整个列表 (${videoInfo.playlist_count} 项)`
                  : "下载整个列表"}
          </button>
        )}
      </div>

      {!isImage && <button
        type="button"
        onClick={() => setShowAdvanced((visible) => !visible)}
        className="mt-3 flex h-8 items-center gap-2 text-xs font-medium text-muted-foreground transition-colors hover:text-foreground"
      >
        <SlidersHorizontal size={14} />
        高级选项
        {showAdvanced ? <ChevronUp size={14} /> : <ChevronDown size={14} />}
      </button>}

      {!isImage && showAdvanced && (
        <div className="space-y-3 border-t pt-3">
          <FormatGroup title="自动选择">
            <FormatButton
              active={selectedFormat === "best"}
              onClick={() => setSelectedFormat("best")}
            >
              最高画质
            </FormatButton>
            <FormatButton
              active={selectedFormat === "bestaudio"}
              onClick={() => setSelectedFormat("bestaudio")}
            >
              最佳音频
            </FormatButton>
            <FormatButton
              active={selectedFormat === "worst"}
              onClick={() => setSelectedFormat("worst")}
            >
              最小文件
            </FormatButton>
          </FormatGroup>

          {combinedFormats.length > 0 && (
            <FormatGroup title="视频 + 音频">
              {combinedFormats.sort(sortByHeight).map((format) => (
                <FormatButton
                  key={format.format_id}
                  active={selectedFormat === format.format_id}
                  onClick={() => setSelectedFormat(format.format_id)}
                >
                  {formatLabel(format)}
                </FormatButton>
              ))}
            </FormatGroup>
          )}

          {videoOnlyFormats.length > 0 && (
            <FormatGroup title="仅视频">
              {videoOnlyFormats
                .sort(sortByHeight)
                .slice(0, 12)
                .map((format) => (
                  <FormatButton
                    key={format.format_id}
                    active={selectedFormat === format.format_id}
                    onClick={() => setSelectedFormat(format.format_id)}
                  >
                    {formatLabel(format)}
                  </FormatButton>
                ))}
            </FormatGroup>
          )}

          {audioOnlyFormats.length > 0 && (
            <FormatGroup title="仅音频">
              {audioOnlyFormats.map((format) => (
                <FormatButton
                  key={format.format_id}
                  active={selectedFormat === format.format_id}
                  onClick={() => setSelectedFormat(format.format_id)}
                >
                  .{format.ext}
                  {format.filesize ? ` (${formatBytes(format.filesize)})` : ""}
                </FormatButton>
              ))}
            </FormatGroup>
          )}
        </div>
      )}
    </div>
  );
}

function FormatGroup({
  title,
  children,
}: {
  title: string;
  children: React.ReactNode;
}) {
  return (
    <div>
      <p className="mb-1.5 text-xs font-medium text-muted-foreground">{title}</p>
      <div className="flex flex-wrap gap-2">{children}</div>
    </div>
  );
}

function FormatButton({
  active,
  onClick,
  children,
}: {
  active: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        "rounded-lg border px-3 py-1.5 text-xs transition-colors",
        active
          ? "border-primary bg-primary/10 font-medium text-primary"
          : "hover:border-primary/50 hover:bg-accent"
      )}
    >
      {children}
    </button>
  );
}
