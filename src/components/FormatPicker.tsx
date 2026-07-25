import { useState } from "react";
import { Download, X, ListVideo, Loader2 } from "lucide-react";
import { useDownloadStore } from "@/stores/downloadStore";
import { detectPlatform } from "@/lib/platform";
import { formatBytes } from "@/lib/utils";
import { cn } from "@/lib/utils";

export function FormatPicker() {
  const [isStarting, setIsStarting] = useState(false);
  const {
    videoInfo,
    selectedFormat,
    setSelectedFormat,
    startDownload,
    startBatchDownload,
    clearVideoInfo,
  } = useDownloadStore();

  if (!videoInfo) return null;

  const platform = detectPlatform(videoInfo.webpage_url);

  // Group formats: video+audio combined, video only, audio only
  const combinedFormats = videoInfo.formats.filter(
    (f) => f.vcodec !== "none" && f.acodec !== "none"
  );
  const videoOnlyFormats = videoInfo.formats.filter(
    (f) => f.vcodec !== "none" && f.acodec === "none"
  );
  const audioOnlyFormats = videoInfo.formats.filter(
    (f) => f.vcodec === "none" && f.acodec !== "none"
  );

  // Sort by height descending
  const sortByHeight = (a: { height: number | null }, b: { height: number | null }) =>
    (b.height || 0) - (a.height || 0);

  const formatLabel = (f: { height: number | null; ext: string; filesize: number | null; format_note: string | null }) => {
    const quality = f.height ? `${f.height}p` : f.format_note || "unknown";
    const size = f.filesize ? ` (${formatBytes(f.filesize)})` : "";
    return `${quality} .${f.ext}${size}`;
  };

  const handleDownload = async () => {
    if (isStarting) return;
    setIsStarting(true);
    try {
      if (videoInfo.is_playlist) {
        await startBatchDownload(videoInfo.webpage_url, selectedFormat);
      } else {
        await startDownload(videoInfo.webpage_url, selectedFormat);
      }
      clearVideoInfo();
    } catch {
      // The store keeps the error visible next to the URL input.
    } finally {
      setIsStarting(false);
    }
  };

  return (
    <div className="rounded-xl border bg-card p-4 shadow-sm">
      <div className="flex items-start justify-between">
        <div className="flex items-start gap-3">
          {videoInfo.thumbnail && (
            <img
              src={videoInfo.thumbnail}
              alt=""
              referrerPolicy="no-referrer"
              className="h-16 w-28 rounded-lg object-cover"
            />
          )}
          <div>
            <div className="flex items-center gap-2">
              <span
                className="rounded px-1.5 py-0.5 text-xs font-medium text-white"
                style={{ backgroundColor: platform.color }}
              >
                {platform.icon} {platform.name}
              </span>
              {videoInfo.is_playlist && (
                <span className="rounded bg-secondary px-1.5 py-0.5 text-xs text-secondary-foreground">
                  播放列表 ({videoInfo.playlist_count} 个视频)
                </span>
              )}
            </div>
            <h3 className="mt-1 line-clamp-2 text-sm font-medium">
              {videoInfo.title}
            </h3>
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
        <button
          onClick={clearVideoInfo}
          className="rounded-md p-1 text-muted-foreground hover:bg-accent hover:text-foreground"
        >
          <X size={16} />
        </button>
      </div>

      <div className="mt-4 space-y-3">
        {/* Combined formats (video + audio) */}
        {combinedFormats.length > 0 && (
          <div>
            <p className="mb-1.5 text-xs font-medium text-muted-foreground">
              视频 + 音频
            </p>
            <div className="flex flex-wrap gap-2">
              {combinedFormats.sort(sortByHeight).map((f) => (
                <button
                  key={f.format_id}
                  onClick={() => setSelectedFormat(f.format_id)}
                  className={cn(
                    "rounded-lg border px-3 py-1.5 text-xs transition-all",
                    selectedFormat === f.format_id
                      ? "border-primary bg-primary/10 text-primary font-medium"
                      : "hover:border-primary/50 hover:bg-accent"
                  )}
                >
                  {formatLabel(f)}
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Video only */}
        {videoOnlyFormats.length > 0 && (
          <div>
            <p className="mb-1.5 text-xs font-medium text-muted-foreground">
              仅视频
            </p>
            <div className="flex flex-wrap gap-2">
              {videoOnlyFormats.sort(sortByHeight).slice(0, 8).map((f) => (
                <button
                  key={f.format_id}
                  onClick={() => setSelectedFormat(f.format_id)}
                  className={cn(
                    "rounded-lg border px-3 py-1.5 text-xs transition-all",
                    selectedFormat === f.format_id
                      ? "border-primary bg-primary/10 text-primary font-medium"
                      : "hover:border-primary/50 hover:bg-accent"
                  )}
                >
                  {formatLabel(f)}
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Audio only */}
        {audioOnlyFormats.length > 0 && (
          <div>
            <p className="mb-1.5 text-xs font-medium text-muted-foreground">
              仅音频
            </p>
            <div className="flex flex-wrap gap-2">
              {audioOnlyFormats.map((f) => (
                <button
                  key={f.format_id}
                  onClick={() => setSelectedFormat(f.format_id)}
                  className={cn(
                    "rounded-lg border px-3 py-1.5 text-xs transition-all",
                    selectedFormat === f.format_id
                      ? "border-primary bg-primary/10 text-primary font-medium"
                      : "hover:border-primary/50 hover:bg-accent"
                  )}
                >
                  .{f.ext}
                  {f.filesize ? ` (${formatBytes(f.filesize)})` : ""}
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Best format option */}
        <div className="flex flex-wrap gap-2">
          <button
            onClick={() => setSelectedFormat("best")}
            className={cn(
              "rounded-lg border px-3 py-1.5 text-xs transition-all",
              selectedFormat === "best"
                ? "border-primary bg-primary/10 text-primary font-medium"
                : "hover:border-primary/50 hover:bg-accent"
            )}
          >
            最佳质量 (自动)
          </button>
          <button
            onClick={() => setSelectedFormat("bestvideo+bestaudio")}
            disabled={!videoInfo.ffmpeg_available}
            title={
              videoInfo.ffmpeg_available
                ? "最佳视频和音频"
                : "未检测到 FFmpeg，无法合并视频和音频"
            }
            className={cn(
              "rounded-lg border px-3 py-1.5 text-xs transition-all",
              selectedFormat === "bestvideo+bestaudio"
                ? "border-primary bg-primary/10 text-primary font-medium"
                : "hover:border-primary/50 hover:bg-accent",
              "disabled:cursor-not-allowed disabled:opacity-40"
            )}
          >
            最佳视频+音频合并
          </button>
          <button
            onClick={() => setSelectedFormat("bestaudio")}
            className={cn(
              "rounded-lg border px-3 py-1.5 text-xs transition-all",
              selectedFormat === "bestaudio"
                ? "border-primary bg-primary/10 text-primary font-medium"
                : "hover:border-primary/50 hover:bg-accent"
            )}
          >
            最佳音频
          </button>
          <button
            onClick={() => setSelectedFormat("worst")}
            className={cn(
              "rounded-lg border px-3 py-1.5 text-xs transition-all",
              selectedFormat === "worst"
                ? "border-primary bg-primary/10 text-primary font-medium"
                : "hover:border-primary/50 hover:bg-accent"
            )}
          >
            最小文件
          </button>
        </div>
      </div>

      <button
        onClick={handleDownload}
        disabled={isStarting}
        className="mt-4 flex w-full items-center justify-center gap-2 rounded-lg bg-primary py-2.5 text-sm font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:cursor-not-allowed disabled:opacity-60"
      >
        {isStarting ? (
          <>
            <Loader2 size={16} className="animate-spin" />
            正在创建任务...
          </>
        ) : videoInfo.is_playlist ? (
          <>
            <ListVideo size={16} />
            下载整个播放列表 ({videoInfo.playlist_count || "多"} 个视频)
          </>
        ) : (
          <>
            <Download size={16} />
            开始下载
          </>
        )}
      </button>
    </div>
  );
}
