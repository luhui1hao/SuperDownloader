import { beforeEach, describe, expect, it, vi } from "vitest";
import { listen } from "@tauri-apps/api/event";

const { checkMock, getVersionMock, invokeMock } = vi.hoisted(() => ({
  checkMock: vi.fn(),
  getVersionMock: vi.fn(),
  invokeMock: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: getVersionMock }));
vi.mock("@tauri-apps/plugin-updater", () => ({ check: checkMock }));

import {
  type DownloadTask,
  type VideoInfo,
  useDownloadStore,
} from "./downloadStore";

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((resolvePromise, rejectPromise) => {
    resolve = resolvePromise;
    reject = rejectPromise;
  });
  return { promise, reject, resolve };
}

function videoInfo(title: string): VideoInfo {
  return {
    id: title,
    title,
    duration: 60,
    thumbnail: null,
    uploader: "Uploader",
    webpage_url: `https://example.com/${title}`,
    playlist_url: null,
    playlist_title: null,
    formats: [],
    media_type: "Video",
    is_playlist: false,
    playlist_count: null,
    current_index: null,
    ffmpeg_available: true,
    browser_used: null,
    browser_cookie_file: null,
  };
}

function task(id: string, createdAt = 0): DownloadTask {
  return {
    id,
    created_at: createdAt,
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
  };
}

describe("downloadStore", () => {
  beforeEach(() => {
    checkMock.mockReset();
    getVersionMock.mockReset();
    invokeMock.mockReset();
    useDownloadStore.setState({
      appVersion: null,
      videoInfo: null,
      isParsing: false,
      parseError: null,
      authRequiredUrl: null,
      tasks: [],
      config: null,
      selectedFormat: "best",
    });
  });

  it("loads and stores the installed application version", async () => {
    getVersionMock.mockResolvedValue("0.2.2");

    await useDownloadStore.getState().loadAppVersion();

    expect(useDownloadStore.getState().appVersion).toBe("0.2.2");
  });

  it("reports the installed version when no update is available", async () => {
    getVersionMock.mockResolvedValue("0.2.2");
    checkMock.mockResolvedValue(null);
    const progress = vi.fn();

    const result = await useDownloadStore
      .getState()
      .installAppUpdate(progress);

    expect(result).toEqual({
      status: "not_available",
      currentVersion: "0.2.2",
      message: "当前已是最新版本 0.2.2",
    });
    expect(progress).toHaveBeenCalledWith("正在检查应用更新");
  });

  it("preserves release notes and reports download and install progress", async () => {
    getVersionMock.mockResolvedValue("0.2.2");
    const downloadAndInstall = vi.fn(
      async (onEvent: (event: unknown) => void) => {
        onEvent({ event: "Started", data: { contentLength: 100 } });
        onEvent({ event: "Progress", data: { chunkLength: 40 } });
        onEvent({ event: "Progress", data: { chunkLength: 60 } });
        onEvent({ event: "Finished" });
      }
    );
    checkMock.mockResolvedValue({
      body: "修复 BT 下载稳定性",
      currentVersion: "0.2.2",
      downloadAndInstall,
      version: "0.2.3",
    });
    const messages: string[] = [];

    const result = await useDownloadStore
      .getState()
      .installAppUpdate((message) => messages.push(message));

    expect(result).toEqual({
      status: "installed",
      currentVersion: "0.2.2",
      message: "版本 0.2.3 已安装，重启后生效",
      notes: "修复 BT 下载稳定性",
      version: "0.2.3",
    });
    expect(messages).toEqual([
      "正在检查应用更新",
      "发现新版本 0.2.3",
      "正在下载 0.2.3，0%",
      "正在下载 0.2.3，40%",
      "正在下载 0.2.3，99%",
      "下载完成，正在安装 0.2.3",
    ]);
  });

  it("explains update-service check failures", async () => {
    getVersionMock.mockResolvedValue("0.2.2");
    checkMock.mockRejectedValue(new Error("network offline"));

    await expect(
      useDownloadStore.getState().installAppUpdate()
    ).rejects.toThrow("无法检查应用更新：network offline");
  });

  it("explains updater signature failures", async () => {
    getVersionMock.mockResolvedValue("0.2.2");
    checkMock.mockResolvedValue({
      body: null,
      currentVersion: "0.2.2",
      downloadAndInstall: vi
        .fn()
        .mockRejectedValue(new Error("signature verification failed")),
      version: "0.2.3",
    });

    await expect(
      useDownloadStore.getState().installAppUpdate()
    ).rejects.toThrow("更新包签名验证失败");
  });

  it("passes resolved proxy from backend to updater check", async () => {
    getVersionMock.mockResolvedValue("0.2.3");
    invokeMock.mockImplementation((command) =>
      command === "get_updater_proxy"
        ? Promise.resolve("http://127.0.0.1:7890")
        : Promise.resolve(null)
    );
    checkMock.mockResolvedValue(null);

    await useDownloadStore.getState().installAppUpdate();

    expect(checkMock).toHaveBeenCalledWith({
      timeout: 30000,
      proxy: "http://127.0.0.1:7890",
    });
  });

  it("falls back to configured proxy when backend proxy lookup fails", async () => {
    getVersionMock.mockResolvedValue("0.2.3");
    useDownloadStore.setState({
      config: {
        download_path: "/tmp",
        max_concurrent: 3,
        file_download_concurrency: 4,
        video_fragment_concurrency: 1,
        default_format: "best",
        filename_template: "%(title)s.%(ext)s",
        proxy: "socks5://127.0.0.1:1080",
        preferred_browser: "",
        auto_update_ytdlp: true,
      },
    });
    invokeMock.mockRejectedValueOnce(new Error("unavailable"));
    checkMock.mockResolvedValue(null);

    await useDownloadStore.getState().installAppUpdate();

    expect(checkMock).toHaveBeenCalledWith({
      timeout: 30000,
      proxy: "socks5://127.0.0.1:1080",
    });
  });

  it("ignores a stale parse response", async () => {
    const first = deferred<VideoInfo>();
    const second = deferred<VideoInfo>();
    invokeMock.mockImplementation((_command, args: { url: string }) =>
      args.url.endsWith("first") ? first.promise : second.promise
    );

    const firstRequest = useDownloadStore
      .getState()
      .parseUrl("https://example.com/first");
    const secondRequest = useDownloadStore
      .getState()
      .parseUrl("https://example.com/second");
    second.resolve(videoInfo("second"));
    await secondRequest;
    first.resolve(videoInfo("first"));
    await firstRequest;

    expect(useDownloadStore.getState().videoInfo?.title).toBe("second");
  });

  it("allows the same URL to be parsed repeatedly", async () => {
    invokeMock.mockImplementation((command) =>
      command === "cancel_parse"
        ? Promise.resolve()
        : Promise.resolve(videoInfo("same"))
    );
    const url = "https://example.com/same";

    await useDownloadStore.getState().parseUrl(url);
    useDownloadStore.getState().clearVideoInfo();
    await useDownloadStore.getState().parseUrl(url);

    expect(
      invokeMock.mock.calls.filter(([command]) => command === "parse_url")
    ).toHaveLength(2);
    expect(useDownloadStore.getState().videoInfo?.title).toBe("same");
  });

  it("passes an imported cookie file to the parser", async () => {
    invokeMock.mockResolvedValue(videoInfo("cookie-file"));
    const url = "https://www.youtube.com/shorts/example";
    const cookieFile = "C:\\Users\\test\\youtube-cookies.txt";

    await useDownloadStore.getState().parseUrl(url, undefined, cookieFile);

    expect(invokeMock).toHaveBeenCalledWith(
      "parse_url",
      expect.objectContaining({
        url,
        browser: null,
        cookieFile,
      })
    );
  });

  it("creates a direct file task and refreshes the queue", async () => {
    invokeMock.mockImplementation((command) =>
      command === "get_tasks" ? Promise.resolve([]) : Promise.resolve("file-task")
    );

    await useDownloadStore
      .getState()
      .startFileDownload("https://example.com/archive.zip", "archive.zip");

    expect(invokeMock).toHaveBeenCalledWith("start_file_download", {
      url: "https://example.com/archive.zip",
      filename: "archive.zip",
    });
    expect(invokeMock).toHaveBeenCalledWith("get_tasks");
  });

  it("creates indexed Instagram image tasks", async () => {
    const image: VideoInfo = Object.assign(videoInfo("instagram-image"), {
      current_index: 2,
      media_type: "Image" as const,
      playlist_count: 3,
      playlist_url: "https://www.instagram.com/p/post-id/?img_index=2",
      webpage_url: "https://www.instagram.com/p/post-id/?img_index=2",
    });
    useDownloadStore.setState({ videoInfo: image });
    invokeMock.mockImplementation((command) =>
      command === "get_tasks" ? Promise.resolve([]) : Promise.resolve(["image-task"])
    );

    await useDownloadStore.getState().startImageDownload(true);

    expect(invokeMock).toHaveBeenCalledWith("start_image_download", {
      url: image.playlist_url,
      title: image.title,
      thumbnail: null,
      browser: null,
      browserCookieFile: null,
      currentIndex: 2,
      playlistCount: 3,
      all: true,
    });
    expect(invokeMock).toHaveBeenCalledWith("get_tasks");
  });

  it("starts a grouped batch download with playlist metadata", async () => {
    const playlist: VideoInfo = Object.assign(videoInfo("first-video"), {
      is_playlist: true,
      playlist_count: 5,
      playlist_title: "My Playlist",
      playlist_url: "https://example.com/playlist",
    });
    useDownloadStore.setState({ videoInfo: playlist });
    invokeMock.mockImplementation((command) =>
      command === "get_tasks" ? Promise.resolve([]) : Promise.resolve(["t1", "t2"])
    );

    await useDownloadStore
      .getState()
      .startBatchDownload("https://example.com/playlist", "best");

    expect(invokeMock).toHaveBeenCalledWith("start_batch_download", {
      url: "https://example.com/playlist",
      formatId: "best",
      title: "My Playlist",
      thumbnail: null,
      browser: null,
      browserCookieFile: null,
      playlistCount: 5,
    });
    expect(invokeMock).toHaveBeenCalledWith("get_tasks");
  });

  it("invokes group folder, cancel, retry, and remove commands", async () => {
    invokeMock.mockResolvedValue([]);

    await useDownloadStore.getState().openGroupFolder("group-1");
    await useDownloadStore.getState().cancelGroup("group-1");
    await useDownloadStore.getState().retryGroupFailed("group-1");
    await useDownloadStore.getState().removeGroup("group-1");

    expect(invokeMock).toHaveBeenCalledWith("open_group_folder", { groupId: "group-1" });
    expect(invokeMock).toHaveBeenCalledWith("cancel_group", { groupId: "group-1" });
    expect(invokeMock).toHaveBeenCalledWith("retry_group_failed", { groupId: "group-1" });
    expect(invokeMock).toHaveBeenCalledWith("remove_group", { groupId: "group-1" });
  });

  it("creates a BitTorrent task and refreshes the queue", async () => {
    const magnet =
      "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=archive";
    invokeMock.mockImplementation((command) =>
      command === "get_tasks" ? Promise.resolve([]) : Promise.resolve("torrent-task")
    );

    await useDownloadStore.getState().startTorrentDownload(magnet);

    expect(invokeMock).toHaveBeenCalledWith("start_torrent_download", {
      magnet,
    });
  });

  it("opens the managed qBittorrent window on demand", async () => {
    invokeMock.mockResolvedValue(undefined);

    await useDownloadStore.getState().showQbittorrent();

    expect(invokeMock).toHaveBeenCalledWith("show_qbittorrent");
  });

  it("keeps browser fallback available after an authentication failure", async () => {
    invokeMock.mockRejectedValue(
      "AUTH_REQUIRED:This media requires a browser login"
    );
    const url = "https://example.com/private";

    await useDownloadStore.getState().parseUrl(url, "chrome");

    expect(useDownloadStore.getState().authRequiredUrl).toBe(url);
    expect(useDownloadStore.getState().parseError).toContain("Chrome");
  });

  it("explains when the selected browser cookie database is unavailable", async () => {
    invokeMock.mockRejectedValue(
      "BROWSER_COOKIE_ERROR:The browser cookie database is unavailable"
    );
    const url = "https://example.com/private";

    await useDownloadStore.getState().parseUrl(url, "chrome");

    expect(useDownloadStore.getState().authRequiredUrl).toBe(url);
    expect(useDownloadStore.getState().parseError).toContain("完全退出 Chrome");
  });

  it("distinguishes browser cookie encryption from a locked database", async () => {
    invokeMock.mockRejectedValue(
      "BROWSER_COOKIE_ENCRYPTED:The browser prevents direct cookie decryption"
    );
    const url = "https://example.com/private";

    await useDownloadStore.getState().parseUrl(url, "chrome");

    expect(useDownloadStore.getState().authRequiredUrl).toBe(url);
    expect(useDownloadStore.getState().parseError).toContain("不是关闭浏览器能解决");
  });

  it("offers the Chrome bridge for a locked Instagram login session", async () => {
    invokeMock.mockRejectedValue("BROWSER_COOKIE_ERROR:The browser cookie database is unavailable");
    const url = "https://www.instagram.com/p/DdWYGcgzWjW/";

    await useDownloadStore.getState().parseUrl(url, "chrome");

    expect(useDownloadStore.getState().authRequiredUrl).toBe(url);
    expect(useDownloadStore.getState().parseError).toContain("连接 Chrome");
    expect(useDownloadStore.getState().parseError).not.toContain("完全退出");
  });

  it.each(["BROWSER_COOKIE_ERROR", "BROWSER_COOKIE_ENCRYPTED"])("offers X session synchronization for %s", async (marker) => {
    invokeMock.mockRejectedValue(`${marker}:Chrome session unavailable`);
    const url = "https://x.com/SBK10453131/status/2115308720179851414";
    await useDownloadStore.getState().parseUrl(url, "chrome");
    expect(useDownloadStore.getState().authRequiredUrl).toBe(url);
    expect(useDownloadStore.getState().parseError).toContain("连接 Chrome");
  });

  it("offers the Chrome bridge when Chrome encrypts an Instagram session", async () => {
    invokeMock.mockRejectedValue("BROWSER_COOKIE_ENCRYPTED:The browser prevents direct cookie decryption");
    await useDownloadStore.getState().parseUrl("https://www.instagram.com/p/DdWYGcgzWjW/", "chrome");
    expect(useDownloadStore.getState().parseError).toContain("连接 Chrome");
  });

  it("offers the bridge when Chrome was selected in settings", async () => {
    useDownloadStore.setState({ config: {
      download_path: "C:\\Downloads", max_concurrent: 3, default_format: "best",
      file_download_concurrency: 4,
      video_fragment_concurrency: 1,
      filename_template: "%(title)s.%(ext)s", proxy: "", preferred_browser: "chrome",
      auto_update_ytdlp: true,
    } });
    invokeMock.mockRejectedValue("BROWSER_COOKIE_ERROR:The browser cookie database is unavailable");
    await useDownloadStore.getState().parseUrl("https://www.instagram.com/p/DdWYGcgzWjW/");
    expect(useDownloadStore.getState().parseError).toContain("连接 Chrome");
  });

  it("does not offer browser login for an anonymous Douyin session failure", async () => {
    invokeMock.mockRejectedValue(
      "DOUYIN_SESSION_ERROR:Unable to create an anonymous Douyin session"
    );
    const url = "https://v.douyin.com/example/";

    await useDownloadStore.getState().parseUrl(url);

    expect(useDownloadStore.getState().authRequiredUrl).toBeNull();
    expect(useDownloadStore.getState().parseError).toContain("无需登录");
  });

  it("cancels only the parse request that was cleared", async () => {
    const parse = deferred<VideoInfo>();
    invokeMock.mockImplementation((command) =>
      command === "parse_url" ? parse.promise : Promise.resolve()
    );

    const pending = useDownloadStore
      .getState()
      .parseUrl("https://example.com/video");
    const parseCall = invokeMock.mock.calls.find(
      ([command]) => command === "parse_url"
    );
    const requestId = parseCall?.[1].requestId;
    useDownloadStore.getState().clearVideoInfo();

    await vi.waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("cancel_parse", { requestId });
    });
    parse.resolve(videoInfo("video"));
    await pending;
    expect(useDownloadStore.getState().videoInfo).toBeNull();
  });

  it("does not let an older task refresh overwrite a newer one", async () => {
    const first = deferred<DownloadTask[]>();
    const second = deferred<DownloadTask[]>();
    invokeMock
      .mockImplementationOnce(() => first.promise)
      .mockImplementationOnce(() => second.promise);

    const firstRefresh = useDownloadStore.getState().refreshTasks();
    const secondRefresh = useDownloadStore.getState().refreshTasks();
    second.resolve([task("new")]);
    await secondRefresh;
    first.resolve([task("old")]);
    await firstRefresh;

    expect(useDownloadStore.getState().tasks.map(({ id }) => id)).toEqual([
      "new",
    ]);
  });

  it("orders refreshed tasks newest first", async () => {
    invokeMock.mockResolvedValue([task("older", 100), task("newer", 200)]);

    await useDownloadStore.getState().refreshTasks();

    expect(useDownloadStore.getState().tasks.map(({ id }) => id)).toEqual([
      "newer",
      "older",
    ]);
  });

  it("does not regress active progress when a refresh is older", async () => {
    const current = { ...task("active", 200), status: "Downloading" as const, progress: 72 };
    const stale = { ...current, progress: 18 };
    useDownloadStore.setState({ tasks: [current] });
    invokeMock.mockResolvedValue([stale]);

    await useDownloadStore.getState().refreshTasks();

    expect(useDownloadStore.getState().tasks[0].progress).toBe(72);
  });

  it("keeps the latest file transfer mode when an earlier refresh resolves", async () => {
    const active: DownloadTask = {
      ...task("file"),
      task_type: "File",
      status: "Downloading",
      progress: 10,
      transfer_lanes: 4,
    };
    useDownloadStore.setState({ tasks: [active] });
    const snapshot = deferred<DownloadTask[]>();
    invokeMock.mockReturnValue(snapshot.promise);
    vi.mocked(listen).mockResolvedValue(() => {});
    const unlisten = await useDownloadStore.getState().initProgressListener();
    const onProgress = vi.mocked(listen).mock.calls.find(
      ([eventName]) => eventName === "download-progress"
    )?.[1];

    const refresh = useDownloadStore.getState().refreshTasks();
    onProgress?.({
      event: "download-progress",
      id: 0,
      payload: {
        task_id: active.id,
        status: "Downloading",
        percent: 10,
        speed: "",
        eta: "",
        downloaded_bytes: 10,
        total_bytes: 100,
        transfer_lanes: 1,
        filepath: null,
      },
    });
    snapshot.resolve([active]);
    await refresh;

    expect(useDownloadStore.getState().tasks[0].transfer_lanes).toBe(1);
    unlisten();
    vi.mocked(listen).mockReset();
  });

  it("clears terminal history in one command and preserves active tasks", async () => {
    const completed = task("completed");
    const failed = { ...task("failed"), status: "Failed" as const };
    const active = { ...task("active"), status: "Downloading" as const };
    useDownloadStore.setState({ tasks: [completed, failed, active] });
    invokeMock.mockResolvedValue(2);

    const removed = await useDownloadStore.getState().clearHistory();

    expect(invokeMock).toHaveBeenCalledWith("clear_history");
    expect(removed).toBe(2);
    expect(useDownloadStore.getState().tasks).toEqual([active]);
  });

  it("keeps local history when bulk cleanup fails", async () => {
    const completed = task("completed");
    useDownloadStore.setState({ tasks: [completed] });
    invokeMock.mockRejectedValue(new Error("disk full"));

    await expect(useDownloadStore.getState().clearHistory()).rejects.toThrow(
      "disk full"
    );

    expect(useDownloadStore.getState().tasks).toEqual([completed]);
  });

  it("clears exactly the invalid records returned by the backend", async () => {
    const completed = task("completed");
    const failed = { ...task("failed"), status: "Failed" as const };
    const cancelled = { ...task("cancelled"), status: "Cancelled" as const };
    const active = { ...task("active"), status: "Downloading" as const };
    const paused = { ...task("paused"), status: "Paused" as const };
    const missing = { ...task("missing"), file_missing: true };
    useDownloadStore.setState({ tasks: [completed, failed, cancelled, active, paused, missing] });
    invokeMock.mockResolvedValue(["failed", "cancelled", "missing"]);

    expect(await useDownloadStore.getState().clearInvalidRecords()).toBe(3);

    expect(invokeMock).toHaveBeenCalledWith("clear_invalid_records");
    expect(useDownloadStore.getState().tasks).toEqual([completed, active, paused]);
  });

  it("preserves records that fail after the backend cleanup snapshot", async () => {
    const failed = { ...task("failed"), status: "Failed" as const };
    let finish!: (ids: string[]) => void;
    invokeMock.mockImplementationOnce(() => new Promise<string[]>((resolve) => { finish = resolve; }));
    useDownloadStore.setState({ tasks: [failed] });
    const cleanup = useDownloadStore.getState().clearInvalidRecords();
    const newlyFailed = { ...task("newly-failed"), status: "Failed" as const };
    useDownloadStore.setState({ tasks: [failed, newlyFailed] });
    finish(["failed"]);
    await cleanup;

    expect(useDownloadStore.getState().tasks).toEqual([newlyFailed]);
  });

  it("does not resurrect removed records from an older refresh", async () => {
    const failed = { ...task("failed"), status: "Failed" as const };
    let finishRefresh!: (tasks: DownloadTask[]) => void;
    invokeMock.mockImplementationOnce(() => new Promise<DownloadTask[]>((resolve) => { finishRefresh = resolve; }));
    useDownloadStore.setState({ tasks: [failed] });
    const refresh = useDownloadStore.getState().refreshTasks();
    invokeMock.mockResolvedValueOnce(["failed"]);
    await useDownloadStore.getState().clearInvalidRecords();
    finishRefresh([failed]);
    await refresh;

    expect(useDownloadStore.getState().tasks).toEqual([]);
  });

  it("preserves invalid records when saving cleanup fails", async () => {
    const failed = { ...task("failed"), status: "Failed" as const };
    useDownloadStore.setState({ tasks: [failed] });
    invokeMock.mockRejectedValueOnce(new Error("disk full"));

    await expect(useDownloadStore.getState().clearInvalidRecords()).rejects.toThrow("disk full");
    expect(useDownloadStore.getState().tasks).toEqual([failed]);
  });

  it("consumes pending browser extension URLs, listens for live events, and deduplicates by id", async () => {
    let browserEventHandler:
      | ((event: { payload: { id: string; url: string; createdAt: number } }) => void)
      | undefined;
    const unlistenBrowser = vi.fn();
    const unlistenRemoved = vi.fn();
    vi.mocked(listen)
      .mockImplementationOnce(async (_event, handler) => {
        browserEventHandler = handler as typeof browserEventHandler;
        return unlistenBrowser;
      })
      .mockImplementationOnce(async () => unlistenRemoved);

    const parsed = videoInfo("FromBrowser");
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "consume_pending_browser_url") {
        return {
          id: "req-1",
          url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
          source: "youtube",
          createdAt: 1000,
        };
      }
      if (command === "parse_url") {
        return parsed;
      }
      return undefined;
    });

    const unlisten = await useDownloadStore
      .getState()
      .initBrowserExtensionListener();

    expect(useDownloadStore.getState().inputUrl).toBe(
      "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
    );
    expect(useDownloadStore.getState().browserHandoffSeq).toBeGreaterThan(0);

    // Duplicate id emitted over event must not trigger a second parse_url call.
    const parseCallsBefore = invokeMock.mock.calls.filter(
      ([cmd]) => cmd === "parse_url"
    ).length;
    browserEventHandler?.({
      payload: {
        id: "req-1",
        url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        createdAt: 1000,
      },
    });
    const parseCallsAfterDuplicate = invokeMock.mock.calls.filter(
      ([cmd]) => cmd === "parse_url"
    ).length;
    expect(parseCallsAfterDuplicate).toBe(parseCallsBefore);

    // Distinct id populates inputUrl and triggers parsing.
    browserEventHandler?.({
      payload: {
        id: "req-2",
        url: "https://x.com/alice/status/999",
        createdAt: 1001,
      },
    });
    expect(useDownloadStore.getState().inputUrl).toBe(
      "https://x.com/alice/status/999"
    );
    unlisten();
    expect(unlistenBrowser).toHaveBeenCalledTimes(1);
  });
});
