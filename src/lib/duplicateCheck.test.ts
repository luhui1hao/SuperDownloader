import { describe, expect, it } from "vitest";
import { findDuplicateCompletedTask, normalizeComparableUrl } from "./duplicateCheck";
import type { DownloadTask } from "@/stores/downloadStore";

function makeTask(overrides: Partial<DownloadTask>): DownloadTask {
  return {
    id: "t1",
    created_at: 100,
    url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
    task_type: "Video",
    title: "Demo",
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
    filepath: "/Downloads/Demo.mp4",
    file_missing: false,
    browser: null,
    browser_cookie_file: null,
    downloaded_bytes: 0,
    total_bytes: 0,
    temp_filepath: null,
    aria2_gid: null,
    ...overrides,
  };
}

describe("duplicateCheck", () => {
  it("normalizes YouTube, X/Twitter, tracking params, and magnet hashes", () => {
    expect(
      normalizeComparableUrl("https://youtu.be/dQw4w9WgXcQ?si=abc123")
    ).toBe(
      normalizeComparableUrl("https://www.youtube.com/watch?v=dQw4w9WgXcQ&feature=share")
    );
    expect(
      normalizeComparableUrl("https://twitter.com/alice/status/123?s=20&t=xyz")
    ).toBe(normalizeComparableUrl("https://x.com/alice/status/123/"));
    expect(
      normalizeComparableUrl("magnet:?xt=urn:btih:ABCDEF0123456789ABCDEF0123456789ABCDEF01&dn=Test")
    ).toBe("magnet:abcdef0123456789abcdef0123456789abcdef01");
  });

  it("matches only completed tasks whose files still exist on disk", () => {
    const missing = makeTask({ id: "missing", file_missing: true, created_at: 200 });
    const failed = makeTask({ id: "failed", status: "Failed", created_at: 300 });
    const completed = makeTask({ id: "ok", created_at: 150 });

    expect(
      findDuplicateCompletedTask(
        [missing, failed, completed],
        "https://youtu.be/dQw4w9WgXcQ?si=share"
      )?.id
    ).toBe("ok");

    expect(
      findDuplicateCompletedTask([missing, failed], "https://youtu.be/dQw4w9WgXcQ")
    ).toBeNull();
  });
});
