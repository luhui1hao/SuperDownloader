import { describe, expect, it } from "vitest";
import type { DownloadTask } from "@/stores/downloadStore";
import { extractBasename, groupTasks } from "./taskGroups";

function makeTask(
  id: string,
  overrides: Partial<DownloadTask> = {}
): DownloadTask {
  return {
    id,
    created_at: 100,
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
    filepath: `/Downloads/${id}.mp4`,
    browser: null,
    browser_cookie_file: null,
    downloaded_bytes: 0,
    total_bytes: 0,
    temp_filepath: null,
    aria2_gid: null,
    ...overrides,
  };
}

describe("taskGroups", () => {
  it("groups tasks by group_id, orders children by index, and sorts entries newest first", () => {
    const entries = groupTasks([
      makeTask("single-old", { created_at: 50 }),
      makeTask("g1-2", {
        created_at: 200,
        group_id: "g1",
        group_title: "合集 A",
        group_dir: "/Downloads/合集 A",
        group_index: 2,
        group_count: 2,
      }),
      makeTask("g1-1", {
        created_at: 200,
        group_id: "g1",
        group_title: "合集 A",
        group_dir: "/Downloads/合集 A",
        group_index: 1,
        group_count: 2,
        thumbnail: "https://example.com/thumb1.jpg",
      }),
      makeTask("single-new", { created_at: 300 }),
    ]);

    expect(entries.map((entry) => entry.kind)).toEqual(["single", "group", "single"]);
    expect(entries[0].kind === "single" && entries[0].task.id).toBe("single-new");
    expect(entries[2].kind === "single" && entries[2].task.id).toBe("single-old");

    const groupEntry = entries[1];
    expect(groupEntry.kind).toBe("group");
    if (groupEntry.kind === "group") {
      expect(groupEntry.group.title).toBe("合集 A");
      expect(groupEntry.group.dir).toBe("/Downloads/合集 A");
      expect(groupEntry.group.thumbnail).toBe("https://example.com/thumb1.jpg");
      expect(groupEntry.group.tasks.map((task) => task.id)).toEqual(["g1-1", "g1-2"]);
      expect(groupEntry.group.status).toBe("Completed");
      expect(groupEntry.group.overallProgress).toBe(100);
    }
  });

  it("computes aggregate active progress and mixed media flags", () => {
    const entries = groupTasks([
      makeTask("item-1", {
        group_id: "mix",
        group_title: "图文贴",
        group_index: 1,
        task_type: "Image",
        status: "Completed",
        progress: 100,
      }),
      makeTask("item-2", {
        group_id: "mix",
        group_title: "图文贴",
        group_index: 2,
        task_type: "Video",
        status: "Downloading",
        progress: 50,
      }),
      makeTask("item-3", {
        group_id: "mix",
        group_title: "图文贴",
        group_index: 3,
        task_type: "Image",
        status: "Pending",
        progress: 0,
      }),
    ]);

    expect(entries).toHaveLength(1);
    const entry = entries[0];
    expect(entry.kind).toBe("group");
    if (entry.kind === "group") {
      expect(entry.group.status).toBe("Downloading");
      expect(entry.group.hasVideo).toBe(true);
      expect(entry.group.hasImage).toBe(true);
      expect(entry.group.completedCount).toBe(1);
      expect(entry.group.downloadingCount).toBe(1);
      expect(entry.group.pendingCount).toBe(1);
      expect(entry.group.activeCount).toBe(2);
      expect(entry.group.overallProgress).toBeCloseTo(50, 1);
    }
  });

  it("marks groups with both completed and failed items as PartialFailed", () => {
    const entries = groupTasks([
      makeTask("ok", { group_id: "g2", group_index: 1, status: "Completed" }),
      makeTask("err", {
        group_id: "g2",
        group_index: 2,
        status: "Failed",
        progress: 0,
        error: "network error",
      }),
    ]);

    expect(entries[0].kind).toBe("group");
    if (entries[0].kind === "group") {
      expect(entries[0].group.status).toBe("PartialFailed");
      expect(entries[0].group.completedCount).toBe(1);
      expect(entries[0].group.failedCount).toBe(1);
    }
  });

  it("unwraps a singleton group into a regular single task entry", () => {
    const entries = groupTasks([
      makeTask("only", { group_id: "solo", group_title: "Solo", group_index: 1 }),
    ]);

    expect(entries).toHaveLength(1);
    expect(entries[0].kind).toBe("single");
  });

  it("extracts basenames across POSIX and Windows file paths", () => {
    expect(extractBasename("/Users/test/Downloads/合集/01 - video.mp4")).toBe(
      "01 - video.mp4"
    );
    expect(extractBasename("C:\\Downloads\\合集\\photo [图片 01].jpg")).toBe(
      "photo [图片 01].jpg"
    );
  });
});
