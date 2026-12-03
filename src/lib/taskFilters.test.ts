import { describe, expect, it } from "vitest";
import type { DownloadTask } from "@/stores/downloadStore";
import {
  filterHistoryTasks,
  historyTaskCounts,
  isTerminalTask,
  isInvalidTask,
} from "./taskFilters";

function task(
  id: string,
  overrides: Partial<DownloadTask> = {}
): DownloadTask {
  return {
    id,
    created_at: 1,
    url: `https://example.com/${id}`,
    task_type: "Video",
    title: id,
    format_id: "best",
    is_playlist: false,
    playlist_index: null,
    playlist_count: null,
    status: "Completed",
    progress: 100,
    speed: "",
    eta: "",
    error: null,
    thumbnail: null,
    filepath: `C:\\Downloads\\${id}.mp4`,
    browser: null,
    browser_cookie_file: null,
    downloaded_bytes: 0,
    total_bytes: 0,
    temp_filepath: null,
    aria2_gid: null,
    ...overrides,
  };
}

const tasks = [
  task("Bilibili Course", { task_type: "Video" }),
  task("archive", {
    task_type: "File",
    status: "Failed",
    url: "https://cdn.example.com/Release.ZIP",
    filepath: null,
  }),
  task("ubuntu", {
    task_type: "Torrent",
    status: "Cancelled",
    filepath: "D:\\ISO\\Ubuntu.iso",
  }),
  task("active", { status: "Downloading" }),
];

describe("history task filters", () => {
  it("marks only failed, cancelled and confirmed missing downloads as invalid", () => {
    expect(isInvalidTask(task("valid"))).toBe(false);
    expect(isInvalidTask(task("missing", { file_missing: true }))).toBe(true);
    expect(isInvalidTask(task("failed", { status: "Failed" }))).toBe(true);
    expect(isInvalidTask(task("cancelled", { status: "Cancelled" }))).toBe(true);
    for (const status of ["Pending", "Downloading", "Paused"] as const) {
      expect(isInvalidTask(task(status, { status, file_missing: true }))).toBe(false);
    }
  });
  it("recognizes only terminal tasks as history", () => {
    expect(tasks.map(isTerminalTask)).toEqual([true, true, true, false]);
  });

  it("searches title, URL, and file path without case sensitivity", () => {
    const defaults = { type: "all" as const, status: "all" as const };

    expect(filterHistoryTasks(tasks, { ...defaults, query: "bilibili" })).toHaveLength(1);
    expect(filterHistoryTasks(tasks, { ...defaults, query: "release.zip" })[0].id).toBe("archive");
    expect(filterHistoryTasks(tasks, { ...defaults, query: "ubuntu.ISO" })[0].id).toBe("ubuntu");

    const grouped = [
      task("ep1", {
        group_id: "g1",
        group_title: "Rust 入门系列",
        group_dir: "/Downloads/Rust 入门系列",
      }),
    ];
    expect(filterHistoryTasks(grouped, { ...defaults, query: "入门系列" })).toHaveLength(1);
  });

  it("combines task type and terminal status filters", () => {
    expect(
      filterHistoryTasks(tasks, {
        query: "",
        type: "File",
        status: "Failed",
      }).map(({ id }) => id)
    ).toEqual(["archive"]);

    expect(
      filterHistoryTasks(tasks, {
        query: "",
        type: "Video",
        status: "Failed",
      })
    ).toEqual([]);
  });

  it("counts terminal tasks by type and status", () => {
    expect(historyTaskCounts(tasks)).toEqual({
      total: 3,
      byType: { Video: 1, Image: 0, File: 1, Torrent: 1 },
      byStatus: { Completed: 1, Failed: 1, Cancelled: 1 },
    });
  });
});
