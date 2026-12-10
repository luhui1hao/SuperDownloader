import { useEffect, useMemo, useState } from "react";
import {
  CheckCircle2,
  CheckSquare,
  ChevronDown,
  ChevronUp,
  Download,
  FilePlay,
  Film,
  FolderOpen,
  Images,
  ListVideo,
  Loader2,
  Music,
  Scissors,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  Subtitles,
  X,
} from "lucide-react";
import {
  type AudioExtractFormat,
  type PlaylistItemPreview,
  type SubtitleMode,
  useDownloadStore,
} from "@/stores/downloadStore";
import { detectPlatform } from "@/lib/platform";
import { findDuplicateCompletedTask } from "@/lib/duplicateCheck";
import {
  AUDIO_FORMAT_OPTIONS,
  SUBTITLE_PRESETS,
  formatMediaDuration,
  partitionSubtitleTracks,
  pickDefaultSubtitleSelection,
  validateClipRange,
} from "@/lib/mediaOptions";
import { formatBytes, cn } from "@/lib/utils";
import { PlaylistItemPicker } from "./PlaylistItemPicker";
import { VisualClipBar } from "./VisualClipBar";

type OutputMode = "video" | "mp4" | "audio";

export function FormatPicker() {
  const [pendingAction, setPendingAction] = useState<"single" | "playlist" | null>(null);
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [showAllSubtitles, setShowAllSubtitles] = useState(false);
  const [showClipInputs, setShowClipInputs] = useState(false);
  const [lastAudioFormat, setLastAudioFormat] =
    useState<Exclude<AudioExtractFormat, "none">>("mp3");

  // Playlist / multi-image picker state
  const [pickerOpen, setPickerOpen] = useState(false);
  const [playlistItems, setPlaylistItems] = useState<PlaylistItemPreview[]>([]);
  const [pickerLoading, setPickerLoading] = useState(false);
  const [pickerError, setPickerError] = useState<string | null>(null);
  const [selectedIndices, setSelectedIndices] = useState<number[]>([]);

  const {
    videoInfo,
    tasks,
    selectedFormat,
    setSelectedFormat,
    downloadOptions,
    setDownloadOptions,
    fetchPlaylistItems,
    startDownload,
    startBatchDownload,
    startImageDownload,
    openDownload,
    revealDownload,
    clearVideoInfo,
  } = useDownloadStore();

  const videoKey = videoInfo ? `${videoInfo.id}:${videoInfo.webpage_url}` : "";

  useEffect(() => {
    setShowAdvanced(false);
    setShowAllSubtitles(false);
    setShowClipInputs(false);
    setPickerOpen(false);
    setPlaylistItems([]);
    setPickerLoading(false);
    setPickerError(null);
    setSelectedIndices([]);
  }, [videoKey]);

  const subtitles = useMemo(() => videoInfo?.subtitles ?? [], [videoInfo?.subtitles]);
  const duplicateTask = useMemo(() => {
    if (!videoInfo) return null;
    return findDuplicateCompletedTask(tasks, videoInfo.webpage_url);
  }, [tasks, videoInfo]);
  const { primary: primarySubtitles, overflow: overflowSubtitles } = useMemo(
    () => partitionSubtitleTracks(subtitles, downloadOptions.subtitle_langs),
    [subtitles, downloadOptions.subtitle_langs]
  );

  if (!videoInfo) return null;

  const platform = detectPlatform(videoInfo.webpage_url);
  const isImage = videoInfo.media_type === "Image";
  const imageCount = videoInfo.playlist_count || 1;
  const currentImage = Math.min(videoInfo.current_index || 1, imageCount);
  const canPickItems = (isImage && imageCount > 1) || (!isImage && videoInfo.is_playlist);
  const ffmpegAvailable = videoInfo.ffmpeg_available;
  const outputMode: OutputMode =
    downloadOptions.audio_format !== "none"
      ? "audio"
      : downloadOptions.prefer_compatible_mp4
        ? "mp4"
        : "video";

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

  const handleOutputModeChange = (mode: OutputMode) => {
    if (mode === "audio") {
      if (!ffmpegAvailable) return;
      setDownloadOptions({
        prefer_compatible_mp4: false,
        audio_format: lastAudioFormat,
      });
    } else if (mode === "mp4") {
      setDownloadOptions({
        prefer_compatible_mp4: true,
        audio_format: "none",
      });
    } else {
      setDownloadOptions({
        prefer_compatible_mp4: false,
        audio_format: "none",
      });
    }
  };

  const handleAudioFormatChange = (format: Exclude<AudioExtractFormat, "none">) => {
    setLastAudioFormat(format);
    setDownloadOptions({
      prefer_compatible_mp4: false,
      audio_format: format,
    });
  };

  const handleSubtitleModeChange = (mode: SubtitleMode) => {
    if (mode === "embed" && !ffmpegAvailable) return;
    if (mode === "none") {
      setDownloadOptions({ subtitle_mode: "none" });
      return;
    }
    if (downloadOptions.subtitle_langs.length === 0) {
      const defaults = pickDefaultSubtitleSelection(subtitles);
      setDownloadOptions({
        subtitle_mode: mode,
        subtitle_langs: defaults.langs,
        include_auto_subtitles: defaults.includeAuto,
      });
    } else {
      setDownloadOptions({ subtitle_mode: mode });
    }
  };

  const handleToggleSubtitleLang = (lang: string) => {
    const exists = downloadOptions.subtitle_langs.includes(lang);
    const nextLangs = exists
      ? downloadOptions.subtitle_langs.filter((item) => item !== lang)
      : [...downloadOptions.subtitle_langs, lang];
    const hasSelectedAuto = subtitles.some(
      (track) => track.is_auto && nextLangs.includes(track.lang)
    );
    setDownloadOptions({
      subtitle_langs: nextLangs,
      include_auto_subtitles: hasSelectedAuto,
    });
  };

  const handleSelectSubtitlePreset = (langs: string[]) => {
    setDownloadOptions({
      subtitle_langs: langs,
    });
  };

  const loadPlaylistItems = async () => {
    setPickerLoading(true);
    setPickerError(null);
    try {
      const items = await fetchPlaylistItems();
      setPlaylistItems(items);
      setSelectedIndices(items.map((item) => item.index));
    } catch (error) {
      setPickerError(error instanceof Error ? error.message : String(error));
    } finally {
      setPickerLoading(false);
    }
  };

  const handleTogglePicker = () => {
    if (pickerOpen) {
      setPickerOpen(false);
      return;
    }
    setPickerOpen(true);
    if (playlistItems.length === 0 && !pickerLoading) {
      void loadPlaylistItems();
    }
  };

  const handleToggleIndex = (index: number) => {
    setSelectedIndices((current) =>
      current.includes(index)
        ? current.filter((item) => item !== index)
        : [...current, index].sort((a, b) => a - b)
    );
  };

  const handleSelectAllItems = () => {
    setSelectedIndices(playlistItems.map((item) => item.index));
  };

  const handleInvertItems = () => {
    const selectedSet = new Set(selectedIndices);
    setSelectedIndices(
      playlistItems
        .map((item) => item.index)
        .filter((index) => !selectedSet.has(index))
    );
  };

  const handleClearItems = () => {
    setSelectedIndices([]);
  };

  const useCustomSelection = pickerOpen && playlistItems.length > 0;
  const selectionDisabled = useCustomSelection && selectedIndices.length === 0;
  const clipStart = downloadOptions.clip_start ?? "";
  const clipEnd = downloadOptions.clip_end ?? "";
  const hasClip = Boolean(clipStart.trim() || clipEnd.trim());
  const clipError = !isImage ? validateClipRange(clipStart, clipEnd) : null;

  const runDownload = async (playlist: boolean) => {
    if (pendingAction || clipError) return;
    if (playlist && selectionDisabled) return;
    setPendingAction(playlist ? "playlist" : "single");
    try {
      const pickedIndices =
        playlist && useCustomSelection ? selectedIndices : undefined;
      if (isImage) {
        await startImageDownload(playlist, pickedIndices);
      } else if (playlist) {
        await startBatchDownload(
          videoInfo.playlist_url || videoInfo.webpage_url,
          selectedFormat,
          pickedIndices,
          downloadOptions
        );
      } else {
        await startDownload(videoInfo.webpage_url, selectedFormat, downloadOptions);
      }
      clearVideoInfo();
    } catch {
      // The store keeps the error visible below the URL input.
    } finally {
      setPendingAction(null);
    }
  };

  const subtitleSuffix =
    outputMode !== "audio" && downloadOptions.subtitle_mode !== "none"
      ? downloadOptions.subtitle_mode === "embed"
        ? " + 内嵌字幕"
        : " + 外挂字幕"
      : "";

  const primaryLabel = isImage
    ? imageCount > 1
      ? "下载当前图片"
      : "下载图片"
    : outputMode === "audio"
      ? `提取 ${downloadOptions.audio_format.toUpperCase()} 音频`
      : outputMode === "mp4"
        ? `下载兼容性 MP4${subtitleSuffix}`
        : selectedFormat === "best" || selectedFormat === "bestvideo+bestaudio"
          ? `下载最高画质${subtitleSuffix}`
          : `下载所选格式${subtitleSuffix}`;

  const batchLabel = isImage
    ? useCustomSelection
      ? `下载已选图片 (${selectedIndices.length}/${playlistItems.length})`
      : `下载全部图片 (${imageCount} 张)`
    : useCustomSelection
      ? `下载已选 (${selectedIndices.length}/${playlistItems.length} 项)`
      : videoInfo.playlist_count
        ? `下载整个列表 (${videoInfo.playlist_count} 项)`
        : "下载整个列表";

  const durationText = formatMediaDuration(videoInfo.duration);
  const visibleSubtitles = showAllSubtitles
    ? [...primarySubtitles, ...overflowSubtitles]
    : primarySubtitles;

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
              {!isImage && subtitles.length > 0 && (
                <span className="inline-flex items-center gap-1 rounded bg-secondary px-1.5 py-0.5 text-xs text-secondary-foreground">
                  <Subtitles size={11} />
                  {subtitles.length} 种字幕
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
            {!isImage &&
              videoInfo.is_playlist &&
              videoInfo.playlist_title &&
              videoInfo.playlist_title !== videoInfo.title && (
                <p className="mt-0.5 truncate text-xs text-muted-foreground">
                  当前视频: {videoInfo.title}
                </p>
              )}
            {(videoInfo.uploader || durationText) && (
              <p className="mt-0.5 text-xs text-muted-foreground">
                {[videoInfo.uploader, durationText].filter(Boolean).join(" · ")}
              </p>
            )}
          </div>
        </div>
      </div>

      {/* Video Output Mode & Subtitles Bar */}
      {!isImage && (
        <div className="mt-3.5 space-y-2.5 rounded-xl border border-border/70 bg-background/55 p-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <span className="text-xs font-medium text-muted-foreground">输出</span>
              <div
                role="group"
                aria-label="输出模式"
                className="flex items-center gap-0.5 rounded-[9px] bg-secondary p-[2px]"
              >
                <SegmentButton
                  active={outputMode === "video"}
                  onClick={() => handleOutputModeChange("video")}
                >
                  <Film size={12} />
                  原画质视频
                </SegmentButton>
                <SegmentButton
                  active={outputMode === "mp4"}
                  onClick={() => handleOutputModeChange("mp4")}
                  title="优先拉取 H.264 + AAC 并封装 MP4，兼容 QuickTime、微信与剪映"
                >
                  <ShieldCheck size={12} />
                  兼容性 MP4
                </SegmentButton>
                <SegmentButton
                  active={outputMode === "audio"}
                  disabled={!ffmpegAvailable}
                  title={ffmpegAvailable ? "仅提取音频并自动写入封面与元信息" : "需要内置 FFmpeg"}
                  onClick={() => handleOutputModeChange("audio")}
                >
                  <Music size={12} />
                  提取音频
                </SegmentButton>
              </div>
            </div>

            {outputMode === "audio" ? (
              <div className="flex items-center gap-1.5">
                {AUDIO_FORMAT_OPTIONS.map((option) => (
                  <button
                    key={option.value}
                    type="button"
                    aria-pressed={downloadOptions.audio_format === option.value}
                    title={option.hint}
                    onClick={() => handleAudioFormatChange(option.value)}
                    className={cn(
                      "rounded-md border px-2 py-0.5 text-xs font-medium transition-colors",
                      downloadOptions.audio_format === option.value
                        ? "border-primary bg-primary/10 text-primary"
                        : "border-border/80 bg-card text-muted-foreground hover:text-foreground"
                    )}
                  >
                    {option.label}
                  </button>
                ))}
              </div>
            ) : (
              <div className="flex items-center gap-2">
                <span className="text-xs font-medium text-muted-foreground">字幕</span>
                <div
                  role="group"
                  aria-label="字幕模式"
                  className="flex items-center gap-0.5 rounded-[9px] bg-secondary p-[2px]"
                >
                  <SegmentButton
                    active={downloadOptions.subtitle_mode === "none"}
                    onClick={() => handleSubtitleModeChange("none")}
                  >
                    无
                  </SegmentButton>
                  <SegmentButton
                    active={downloadOptions.subtitle_mode === "sidecar"}
                    onClick={() => handleSubtitleModeChange("sidecar")}
                    title="下载独立的 .srt 字幕文件"
                  >
                    外挂 SRT
                  </SegmentButton>
                  <SegmentButton
                    active={downloadOptions.subtitle_mode === "embed"}
                    disabled={!ffmpegAvailable}
                    title={ffmpegAvailable ? "直接封装进视频文件" : "需要内置 FFmpeg"}
                    onClick={() => handleSubtitleModeChange("embed")}
                  >
                    内嵌
                  </SegmentButton>
                </div>
              </div>
            )}
          </div>

          {outputMode === "mp4" && (
            <p className="text-[11px] text-muted-foreground">
              优先选择 H.264 视频与 AAC 音频并封装为 MP4，便于在 QuickTime、iOS、微信和剪映中直接播放。
            </p>
          )}

          {outputMode === "audio" && (
            <p className="text-[11px] text-muted-foreground">
              自动提取最佳音轨并转为 {downloadOptions.audio_format.toUpperCase()}，同时嵌入视频封面与标题元信息。
            </p>
          )}

          {outputMode !== "audio" && downloadOptions.subtitle_mode !== "none" && (
            <div className="space-y-2 border-t border-border/60 pt-2">
              {subtitles.length > 0 ? (
                <>
                  <div className="flex flex-wrap items-center gap-1.5">
                    {visibleSubtitles.map((track) => {
                      const active = downloadOptions.subtitle_langs.includes(track.lang);
                      return (
                        <button
                          key={track.lang}
                          type="button"
                          aria-pressed={active}
                          onClick={() => handleToggleSubtitleLang(track.lang)}
                          className={cn(
                            "inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-[11px] transition-colors",
                            active
                              ? "border-primary bg-primary/10 font-medium text-primary"
                              : "border-border/80 bg-card text-muted-foreground hover:border-primary/40 hover:text-foreground"
                          )}
                        >
                          <span>{track.name}</span>
                          {track.is_auto && (
                            <span className="rounded bg-secondary px-1 text-[10px] text-muted-foreground">
                              自动
                            </span>
                          )}
                        </button>
                      );
                    })}
                    {overflowSubtitles.length > 0 && (
                      <button
                        type="button"
                        onClick={() => setShowAllSubtitles((value) => !value)}
                        className="rounded-md px-2 py-0.5 text-[11px] font-medium text-primary hover:bg-primary/10"
                      >
                        {showAllSubtitles
                          ? "收起语言"
                          : `展开更多 (+${overflowSubtitles.length})`}
                      </button>
                    )}
                  </div>
                  {downloadOptions.subtitle_langs.length === 0 && (
                    <p className="text-[11px] text-muted-foreground">
                      未勾选具体语言时将自动尝试匹配中文与英文字幕。
                    </p>
                  )}
                </>
              ) : (
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-1.5">
                    {SUBTITLE_PRESETS.map((preset) => {
                      const active =
                        preset.langs.length === downloadOptions.subtitle_langs.length &&
                        preset.langs.every(
                          (lang, idx) => downloadOptions.subtitle_langs[idx] === lang
                        );
                      return (
                        <button
                          key={preset.id}
                          type="button"
                          aria-pressed={active}
                          onClick={() => handleSelectSubtitlePreset(preset.langs)}
                          className={cn(
                            "rounded-md border px-2 py-0.5 text-[11px] transition-colors",
                            active
                              ? "border-primary bg-primary/10 font-medium text-primary"
                              : "border-border/80 bg-card text-muted-foreground hover:text-foreground"
                          )}
                        >
                          {preset.label}
                        </button>
                      );
                    })}
                  </div>
                  <label className="inline-flex cursor-pointer items-center gap-1.5 text-[11px] text-muted-foreground">
                    <input
                      type="checkbox"
                      checked={downloadOptions.include_auto_subtitles}
                      onChange={(event) =>
                        setDownloadOptions({
                          include_auto_subtitles: event.target.checked,
                        })
                      }
                      className="h-3.5 w-3.5 rounded border-input accent-primary"
                    />
                    包含自动字幕
                  </label>
                </div>
              )}
            </div>
          )}

          {/* Clip Segment & SponsorBlock Row */}
          <div className="flex flex-wrap items-center gap-2 border-t border-border/60 pt-2">
            <button
              type="button"
              disabled={!ffmpegAvailable}
              aria-pressed={showClipInputs || hasClip}
              title={ffmpegAvailable ? "只下载指定起止时间段的视频/音频片段" : "需要内置 FFmpeg"}
              onClick={() => {
                if (showClipInputs && !hasClip) {
                  setShowClipInputs(false);
                } else if (showClipInputs && hasClip) {
                  setDownloadOptions({ clip_start: "", clip_end: "" });
                  setShowClipInputs(false);
                } else {
                  setShowClipInputs(true);
                }
              }}
              className={cn(
                "inline-flex h-6 items-center gap-1 rounded-md border px-2 text-[11px] transition-colors disabled:cursor-not-allowed disabled:opacity-40",
                showClipInputs || hasClip
                  ? "border-primary bg-primary/10 font-medium text-primary"
                  : "border-border/80 bg-card text-muted-foreground hover:text-foreground"
              )}
            >
              <Scissors size={11} />
              片段截取
              {hasClip && (
                <span className="tabular-nums">
                  ({clipStart.trim() || "0:00"}-{clipEnd.trim() || "末尾"})
                </span>
              )}
            </button>

            <button
              type="button"
              disabled={!ffmpegAvailable}
              aria-pressed={Boolean(downloadOptions.sponsorblock_remove)}
              title={
                ffmpegAvailable
                  ? "通过 SponsorBlock 自动跳过视频中的赞助商广告、恰饭推广与求三连片段"
                  : "需要内置 FFmpeg"
              }
              onClick={() =>
                setDownloadOptions({
                  sponsorblock_remove: !downloadOptions.sponsorblock_remove,
                })
              }
              className={cn(
                "inline-flex h-6 items-center gap-1 rounded-md border px-2 text-[11px] transition-colors disabled:cursor-not-allowed disabled:opacity-40",
                downloadOptions.sponsorblock_remove
                  ? "border-primary bg-primary/10 font-medium text-primary"
                  : "border-border/80 bg-card text-muted-foreground hover:text-foreground"
              )}
            >
              <Sparkles size={11} />
              跳过广告 (SponsorBlock)
            </button>

            <button
              type="button"
              aria-pressed={Boolean(downloadOptions.archive_markdown)}
              title="下载完成后自动生成包含标题、来源链接与本地媒体引用的 Markdown 归档文件"
              onClick={() =>
                setDownloadOptions({
                  archive_markdown: !downloadOptions.archive_markdown,
                })
              }
              className={cn(
                "inline-flex h-6 items-center gap-1 rounded-md border px-2 text-[11px] transition-colors",
                downloadOptions.archive_markdown
                  ? "border-primary bg-primary/10 font-medium text-primary"
                  : "border-border/80 bg-card text-muted-foreground hover:text-foreground"
              )}
            >
              Markdown 归档
            </button>

            {/bilibili\.com|b23\.tv/i.test(videoInfo.webpage_url) && (
              <button
                type="button"
                aria-pressed={Boolean(downloadOptions.download_danmaku)}
                title="同步拉取 B 站弹幕并转换为同目录 .ass 字幕文件"
                onClick={() =>
                  setDownloadOptions({
                    download_danmaku: !downloadOptions.download_danmaku,
                  })
                }
                className={cn(
                  "inline-flex h-6 items-center gap-1 rounded-md border px-2 text-[11px] transition-colors",
                  downloadOptions.download_danmaku
                    ? "border-primary bg-primary/10 font-medium text-primary"
                    : "border-border/80 bg-card text-muted-foreground hover:text-foreground"
                )}
              >
                <Subtitles size={11} />
                弹幕转 ASS
              </button>
            )}
          </div>

          {showClipInputs && (
            <div className="space-y-1.5">
              {videoInfo.duration != null && videoInfo.duration > 1 && (
                <VisualClipBar
                  duration={videoInfo.duration}
                  clipStart={clipStart}
                  clipEnd={clipEnd}
                  onChange={(start, end) =>
                    setDownloadOptions({ clip_start: start, clip_end: end })
                  }
                />
              )}
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-[11px] text-muted-foreground">时间段</span>
                <input
                  type="text"
                  value={clipStart}
                  onChange={(event) =>
                    setDownloadOptions({ clip_start: event.target.value })
                  }
                  placeholder="00:00"
                  aria-label="片段开始时间"
                  className="h-7 w-24 rounded-md border border-input bg-card px-2 text-center text-xs tabular-nums outline-none focus:border-primary focus:ring-2 focus:ring-primary/15"
                />
                <span className="text-xs text-muted-foreground">至</span>
                <input
                  type="text"
                  value={clipEnd}
                  onChange={(event) =>
                    setDownloadOptions({ clip_end: event.target.value })
                  }
                  placeholder={durationText || "01:30"}
                  aria-label="片段结束时间"
                  className="h-7 w-24 rounded-md border border-input bg-card px-2 text-center text-xs tabular-nums outline-none focus:border-primary focus:ring-2 focus:ring-primary/15"
                />
                {hasClip && (
                  <button
                    type="button"
                    onClick={() =>
                      setDownloadOptions({ clip_start: "", clip_end: "" })
                    }
                    title="清除时间段"
                    aria-label="清除时间段"
                    className="flex h-6 w-6 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground"
                  >
                    <X size={12} />
                  </button>
                )}
                <span className="text-[11px] text-muted-foreground">
                  留空默认从开头或到结尾
                </span>
              </div>
              {clipError && (
                <p className="text-[11px] text-destructive" role="alert">
                  {clipError}
                </p>
              )}
            </div>
          )}
        </div>
      )}

      {/* Duplicate Download Notice */}
      {duplicateTask && (
        <div className="mt-3.5 flex flex-wrap items-center justify-between gap-2 rounded-xl border border-warning/35 bg-warning/10 px-3 py-2 text-xs">
          <div className="flex min-w-0 items-center gap-2 text-foreground">
            <CheckCircle2 size={14} className="shrink-0 text-warning" />
            <span className="truncate">
              已下载过此内容：<strong className="font-medium">{duplicateTask.title}</strong>
            </span>
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            <button
              type="button"
              onClick={() => void openDownload(duplicateTask.id)}
              className="inline-flex h-7 items-center gap-1 rounded-md border bg-card px-2 text-xs font-medium text-foreground transition-colors hover:bg-secondary"
            >
              <FilePlay size={12} />
              打开文件
            </button>
            <button
              type="button"
              onClick={() => void revealDownload(duplicateTask.id)}
              className="inline-flex h-7 items-center gap-1 rounded-md border bg-card px-2 text-xs font-medium text-foreground transition-colors hover:bg-secondary"
            >
              <FolderOpen size={12} />
              定位文件夹
            </button>
          </div>
        </div>
      )}

      {/* Primary Action Buttons */}
      <div className="mt-4 flex flex-col gap-2 sm:flex-row">
        <button
          type="button"
          onClick={() => void runDownload(false)}
          disabled={pendingAction !== null || Boolean(clipError)}
          className="flex h-11 flex-1 items-center justify-center gap-2 rounded-xl bg-primary px-4 text-sm font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:cursor-not-allowed disabled:opacity-60"
        >
          {pendingAction === "single" ? (
            <Loader2 size={16} className="animate-spin" />
          ) : outputMode === "audio" && !isImage ? (
            <Music size={16} />
          ) : (
            <Download size={16} />
          )}
          {pendingAction === "single" ? "正在创建任务..." : primaryLabel}
        </button>

        {canPickItems && (
          <div className="flex gap-2">
            <button
              type="button"
              onClick={() => void runDownload(true)}
              disabled={pendingAction !== null || selectionDisabled}
              className="flex h-11 flex-1 items-center justify-center gap-2 rounded-xl border bg-background/60 px-4 text-sm font-medium transition-colors hover:bg-secondary disabled:cursor-not-allowed disabled:opacity-60 sm:flex-initial"
            >
              {pendingAction === "playlist" ? (
                <Loader2 size={16} className="animate-spin" />
              ) : isImage ? (
                <Images size={16} />
              ) : (
                <ListVideo size={16} />
              )}
              {pendingAction === "playlist" ? "正在解析列表..." : batchLabel}
            </button>

            <button
              type="button"
              onClick={handleTogglePicker}
              aria-expanded={pickerOpen}
              className={cn(
                "flex h-11 shrink-0 items-center justify-center gap-1.5 rounded-xl border px-3 text-xs font-medium transition-colors",
                pickerOpen
                  ? "border-primary/50 bg-primary/10 text-primary"
                  : "bg-background/60 text-muted-foreground hover:bg-secondary hover:text-foreground"
              )}
            >
              <CheckSquare size={14} />
              {isImage ? "选择图片" : "选择条目"}
            </button>
          </div>
        )}
      </div>

      {/* Inline Playlist / Multi-Image Picker */}
      {canPickItems && pickerOpen && (
        <PlaylistItemPicker
          mode={isImage ? "image" : "playlist"}
          items={playlistItems}
          loading={pickerLoading}
          error={pickerError}
          selectedIndices={selectedIndices}
          currentIndex={isImage ? currentImage : null}
          onToggleIndex={handleToggleIndex}
          onSelectAll={handleSelectAllItems}
          onInvertSelection={handleInvertItems}
          onClearSelection={handleClearItems}
          onRetry={() => void loadPlaylistItems()}
        />
      )}

      {!isImage && (
        <button
          type="button"
          onClick={() => setShowAdvanced((visible) => !visible)}
          className="mt-3 flex h-8 items-center gap-2 text-xs font-medium text-muted-foreground transition-colors hover:text-foreground"
        >
          <SlidersHorizontal size={14} />
          高级格式选择
          {showAdvanced ? <ChevronUp size={14} /> : <ChevronDown size={14} />}
        </button>
      )}

      {!isImage && showAdvanced && (
        <div className="space-y-3 border-t pt-3">
          {outputMode === "audio" && (
            <p className="text-xs text-muted-foreground">
              当前处于音频提取模式；若不指定具体音轨，将自动选择最佳音质并转码为{" "}
              {downloadOptions.audio_format.toUpperCase()}。
            </p>
          )}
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

          {outputMode !== "audio" && combinedFormats.length > 0 && (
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

          {outputMode !== "audio" && videoOnlyFormats.length > 0 && (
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

function SegmentButton({
  active,
  disabled,
  title,
  onClick,
  children,
}: {
  active: boolean;
  disabled?: boolean;
  title?: string;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      aria-pressed={active}
      disabled={disabled}
      title={title}
      onClick={onClick}
      className={cn(
        "flex h-6 items-center gap-1 rounded-[7px] px-2 text-xs transition-colors disabled:cursor-not-allowed disabled:opacity-40",
        active
          ? "bg-card font-medium text-foreground shadow-[0_1px_2px_rgba(31,29,26,0.08)]"
          : "text-muted-foreground hover:text-foreground"
      )}
    >
      {children}
    </button>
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
