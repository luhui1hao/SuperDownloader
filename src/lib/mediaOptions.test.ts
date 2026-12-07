import { describe, expect, it } from "vitest";
import {
  DEFAULT_MEDIA_DOWNLOAD_OPTIONS,
  formatMediaDuration,
  getTaskOptionBadges,
  partitionSubtitleTracks,
  pickDefaultSubtitleSelection,
  validateClipRange,
} from "./mediaOptions";
import type { SubtitleTrack } from "@/stores/downloadStore";

describe("mediaOptions", () => {
  it("picks Chinese and English manual subtitles before auto captions", () => {
    const tracks: SubtitleTrack[] = [
      { lang: "ja", name: "日本語", is_auto: false },
      { lang: "zh-Hans", name: "简体中文", is_auto: false },
      { lang: "en", name: "English", is_auto: false },
      { lang: "zh-Hant", name: "繁体中文", is_auto: true },
    ];

    expect(pickDefaultSubtitleSelection(tracks)).toEqual({
      langs: ["zh-Hans", "en"],
      includeAuto: false,
    });
  });

  it("falls back to auto captions when no manual subtitles exist", () => {
    const tracks: SubtitleTrack[] = [
      { lang: "en", name: "English", is_auto: true },
      { lang: "fr", name: "Français", is_auto: true },
    ];

    expect(pickDefaultSubtitleSelection(tracks)).toEqual({
      langs: ["en"],
      includeAuto: true,
    });
  });

  it("partitions manual and common auto tracks into primary while keeping selected overflow tracks visible", () => {
    const tracks: SubtitleTrack[] = [
      { lang: "zh-Hans", name: "简体中文", is_auto: false },
      { lang: "en", name: "English", is_auto: true },
      { lang: "de", name: "Deutsch", is_auto: true },
      { lang: "es", name: "Español", is_auto: true },
    ];

    const partitioned = partitionSubtitleTracks(tracks, ["de"]);
    expect(partitioned.primary.map((track) => track.lang)).toEqual([
      "zh-Hans",
      "en",
      "de",
    ]);
    expect(partitioned.overflow.map((track) => track.lang)).toEqual(["es"]);
  });

  it("formats task option badges cleanly", () => {
    expect(getTaskOptionBadges(DEFAULT_MEDIA_DOWNLOAD_OPTIONS)).toEqual([]);
    expect(
      getTaskOptionBadges({
        ...DEFAULT_MEDIA_DOWNLOAD_OPTIONS,
        prefer_compatible_mp4: true,
        subtitle_mode: "embed",
      })
    ).toEqual(["MP4 兼容", "内嵌字幕"]);
    expect(
      getTaskOptionBadges({
        ...DEFAULT_MEDIA_DOWNLOAD_OPTIONS,
        prefer_compatible_mp4: true,
        audio_format: "flac",
        subtitle_mode: "sidecar",
      })
    ).toEqual(["FLAC"]);
  });

  it("formats media durations into mm:ss and h:mm:ss", () => {
    expect(formatMediaDuration(null)).toBeNull();
    expect(formatMediaDuration(0)).toBeNull();
    expect(formatMediaDuration(65)).toBe("1:05");
    expect(formatMediaDuration(3661)).toBe("1:01:01");
  });

  it("validates clip timestamps and renders clip and SponsorBlock badges", () => {
    expect(validateClipRange("", "")).toBeNull();
    expect(validateClipRange("00:30", "01:45")).toBeNull();
    expect(validateClipRange("01:00", "")).toBeNull();
    expect(validateClipRange("02:00", "01:00")).toBeTruthy();
    expect(validateClipRange("abc", "01:00")).toBeTruthy();
    expect(validateClipRange("00:75", "02:00")).toBeTruthy();

    expect(
      getTaskOptionBadges({
        ...DEFAULT_MEDIA_DOWNLOAD_OPTIONS,
        prefer_compatible_mp4: true,
        clip_start: "00:30",
        clip_end: "02:15",
        sponsorblock_remove: true,
      })
    ).toEqual(["MP4 兼容", "片段 00:30-02:15", "去广告"]);
  });
});
