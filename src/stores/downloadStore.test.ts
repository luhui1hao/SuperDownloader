import { beforeEach, describe, expect, it, vi } from "vitest";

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
    is_playlist: false,
    playlist_count: null,
    ffmpeg_available: true,
    browser_used: null,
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
    status: "Completed",
    progress: 100,
    speed: "",
    eta: "",
    error: null,
    thumbnail: null,
    filepath: `C:\\Downloads\\${id}.mp4`,
    browser: null,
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
});
