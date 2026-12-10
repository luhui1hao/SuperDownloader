import type {
  AudioExtractFormat,
  MediaDownloadOptions,
  SubtitleTrack,
} from "@/stores/downloadStore";

export const DEFAULT_MEDIA_DOWNLOAD_OPTIONS: MediaDownloadOptions = {
  prefer_compatible_mp4: false,
  audio_format: "none",
  subtitle_mode: "none",
  subtitle_langs: [],
  include_auto_subtitles: false,
  clip_start: "",
  clip_end: "",
  sponsorblock_remove: false,
  archive_markdown: false,
  download_danmaku: false,
  live_from_start: false,
};

export const AUDIO_FORMAT_OPTIONS: ReadonlyArray<{
  value: Exclude<AudioExtractFormat, "none">;
  label: string;
  hint: string;
}> = [
  { value: "mp3", label: "MP3", hint: "通用兼容" },
  { value: "m4a", label: "M4A", hint: "Apple / 体积小" },
  { value: "flac", label: "FLAC", hint: "无损音质" },
];

export const SUBTITLE_PRESETS: ReadonlyArray<{
  id: string;
  label: string;
  langs: string[];
}> = [
  { id: "zh-en", label: "中文 + 英文", langs: ["zh.*", "en.*"] },
  { id: "zh", label: "仅中文", langs: ["zh.*"] },
  { id: "en", label: "仅英文", langs: ["en.*"] },
  { id: "all", label: "全部语言", langs: ["all"] },
];

function isChineseLang(lang: string): boolean {
  const lower = lang.toLowerCase();
  return lower === "zh" || lower.startsWith("zh-") || lower.startsWith("zh_");
}

function isEnglishLang(lang: string): boolean {
  const lower = lang.toLowerCase();
  return lower === "en" || lower.startsWith("en-") || lower.startsWith("en_");
}

function isCommonAutoLang(lang: string): boolean {
  const lower = lang.toLowerCase();
  return (
    isChineseLang(lower) ||
    isEnglishLang(lower) ||
    lower === "ja" ||
    lower.startsWith("ja-") ||
    lower === "ko" ||
    lower.startsWith("ko-")
  );
}

/**
 * Picks sensible initial subtitle languages when the user enables subtitles on a parsed video.
 */
export function pickDefaultSubtitleSelection(tracks: SubtitleTrack[]): {
  langs: string[];
  includeAuto: boolean;
} {
  if (tracks.length === 0) {
    return { langs: ["zh.*", "en.*"], includeAuto: true };
  }

  const manual = tracks.filter((track) => !track.is_auto);
  const pool = manual.length > 0 ? manual : tracks;
  const includeAuto = manual.length === 0;

  const picked: string[] = [];
  const zh = pool.find((track) => isChineseLang(track.lang));
  if (zh) picked.push(zh.lang);
  const en = pool.find((track) => isEnglishLang(track.lang));
  if (en && !picked.includes(en.lang)) picked.push(en.lang);

  if (picked.length === 0) {
    picked.push(pool[0].lang);
  }

  return { langs: picked, includeAuto };
}

/**
 * Splits tracks into primary visible tracks (all manual + common auto tracks, or currently selected)
 * and overflow auto tracks that can be revealed on demand.
 */
export function partitionSubtitleTracks(
  tracks: SubtitleTrack[],
  selectedLangs: string[]
): {
  primary: SubtitleTrack[];
  overflow: SubtitleTrack[];
} {
  const selectedSet = new Set(selectedLangs);
  const primary: SubtitleTrack[] = [];
  const overflow: SubtitleTrack[] = [];

  for (const track of tracks) {
    if (!track.is_auto || isCommonAutoLang(track.lang) || selectedSet.has(track.lang)) {
      primary.push(track);
    } else {
      overflow.push(track);
    }
  }

  // If everything was filtered into overflow (e.g. only French/Spanish auto captions), show first 8.
  if (primary.length === 0 && overflow.length > 0) {
    return {
      primary: overflow.slice(0, 8),
      overflow: overflow.slice(8),
    };
  }

  return { primary, overflow };
}

export function parseClipTimestampSeconds(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed || trimmed.length > 16) return null;
  const parts = trimmed.split(":");
  if (parts.length < 1 || parts.length > 3) return null;
  let total = 0;
  for (let idx = 0; idx < parts.length; idx += 1) {
    const part = parts[idx];
    const isLast = idx + 1 === parts.length;
    if (!part) return null;
    if (isLast) {
      if (!/^\d+(?:\.\d+)?$/.test(part)) return null;
      const secs = Number(part);
      if (!Number.isFinite(secs) || secs < 0 || (parts.length > 1 && secs >= 60)) {
        return null;
      }
      total = total * 60 + secs;
    } else {
      if (!/^\d+$/.test(part)) return null;
      const val = Number(part);
      if (parts.length === 3 && idx === 1 && val >= 60) return null;
      total = total * 60 + val;
    }
  }
  return total <= 86400 ? total : null;
}

export function validateClipRange(start: string, end: string): string | null {
  const s = start.trim();
  const e = end.trim();
  if (!s && !e) return null;
  const startSecs = s ? parseClipTimestampSeconds(s) : null;
  if (s && startSecs === null) {
    return "开始时间格式无效，请使用如 00:30 或 01:02:03";
  }
  const endSecs = e ? parseClipTimestampSeconds(e) : null;
  if (e && endSecs === null) {
    return "结束时间格式无效，请使用如 01:30 或 01:02:03";
  }
  if (startSecs !== null && endSecs !== null && endSecs <= startSecs) {
    return "结束时间必须晚于开始时间";
  }
  return null;
}

export function hasCustomMediaOptions(options?: MediaDownloadOptions | null): boolean {
  if (!options) return false;
  return (
    options.prefer_compatible_mp4 ||
    options.audio_format !== "none" ||
    options.subtitle_mode !== "none" ||
    Boolean(options.clip_start?.trim() || options.clip_end?.trim()) ||
    Boolean(options.sponsorblock_remove) ||
    Boolean(options.archive_markdown) ||
    Boolean(options.download_danmaku) ||
    Boolean(options.live_from_start)
  );
}

export function getTaskOptionBadges(options?: MediaDownloadOptions | null): string[] {
  if (!options) return [];
  const badges: string[] = [];
  if (options.audio_format !== "none") {
    badges.push(options.audio_format.toUpperCase());
  } else {
    if (options.prefer_compatible_mp4) {
      badges.push("MP4 兼容");
    }
    if (options.subtitle_mode === "sidecar") {
      badges.push("外挂字幕");
    } else if (options.subtitle_mode === "embed") {
      badges.push("内嵌字幕");
    }
  }
  const clipStart = options.clip_start?.trim() || "";
  const clipEnd = options.clip_end?.trim() || "";
  if (clipStart || clipEnd) {
    badges.push(`片段 ${clipStart || "0:00"}-${clipEnd || "末尾"}`);
  }
  if (options.sponsorblock_remove) {
    badges.push("去广告");
  }
  if (options.archive_markdown) {
    badges.push("MD 归档");
  }
  if (options.download_danmaku) {
    badges.push("弹幕 ASS");
  }
  if (options.live_from_start) {
    badges.push("直播录制");
  }
  return badges;
}

export function formatMediaDuration(seconds: number | null | undefined): string | null {
  if (seconds == null || !Number.isFinite(seconds) || seconds <= 0) {
    return null;
  }
  const total = Math.floor(seconds);
  const hours = Math.floor(total / 3600);
  const mins = Math.floor((total % 3600) / 60);
  const secs = total % 60;
  if (hours > 0) {
    return `${hours}:${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
  }
  return `${mins}:${String(secs).padStart(2, "0")}`;
}
