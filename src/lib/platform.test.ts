import { describe, expect, it } from "vitest";
import { detectPlatform, isDownloadSourceUrl, supportsChromeSessionBridge } from "./platform";

describe("detectPlatform", () => {
  it("recognizes Zhihu answer links", () => {
    const platform = detectPlatform(
      "https://www.zhihu.com/question/641916009/answer/2062868869061021729"
    );

    expect(platform.id).toBe("zhihu");
    expect(platform.name).toBe("知乎");
  });
});

describe("supportsChromeSessionBridge", () => {
  it("accepts supported website hosts without matching lookalike domains or URL text", () => {
    expect(supportsChromeSessionBridge("https://www.instagram.com/p/DdWYGcgzWjW/")).toBe(true);
    expect(supportsChromeSessionBridge("https://youtu.be/example")).toBe(true);
    expect(supportsChromeSessionBridge("https://m.youtube.com/watch?v=example")).toBe(true);
    expect(supportsChromeSessionBridge("https://x.com/user/status/123")).toBe(true);
    expect(supportsChromeSessionBridge("https://twitter.com/user/status/123")).toBe(true);
    expect(supportsChromeSessionBridge("https://www.reddit.com/r/BeAmazed/s/hZqJzJnDfF")).toBe(true);
    expect(supportsChromeSessionBridge("https://www.bilibili.com/video/BV1xx411c7mD")).toBe(true);
    expect(supportsChromeSessionBridge("https://b23.tv/abc123")).toBe(true);
    expect(supportsChromeSessionBridge("https://www.douyin.com/video/712345")).toBe(true);
    expect(supportsChromeSessionBridge("https://www.xiaohongshu.com/explore/6612345")).toBe(true);
    expect(supportsChromeSessionBridge("https://xhslink.com/abc")).toBe(true);
    expect(supportsChromeSessionBridge("https://bilibili.com.evil.example/video/1")).toBe(false);
    expect(supportsChromeSessionBridge("https://douyin.com.evil.example/video/1")).toBe(false);
    expect(supportsChromeSessionBridge("https://xiaohongshu.com.evil.example/explore/1")).toBe(false);
    expect(supportsChromeSessionBridge("https://reddit.com.evil.example/r/BeAmazed")).toBe(false);
    expect(supportsChromeSessionBridge("https://x.com.evil.example/")).toBe(false);
    expect(supportsChromeSessionBridge("https://example.com/?url=x.com")).toBe(false);
    expect(supportsChromeSessionBridge("https://instagram.com.evil.example/")).toBe(false);
    expect(supportsChromeSessionBridge("https://example.com/?url=instagram.com")).toBe(false);
    expect(supportsChromeSessionBridge("file:///instagram.com")).toBe(false);
  });
});

describe("isDownloadSourceUrl", () => {
  it("accepts direct links and BitTorrent magnet links", () => {
    expect(isDownloadSourceUrl("https://example.com/archive.zip")).toBe(true);
    expect(
      isDownloadSourceUrl(
        "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=archive"
      )
    ).toBe(true);
  });

  it("rejects non-download protocols and incomplete magnet links", () => {
    expect(isDownloadSourceUrl("file:///C:/archive.zip")).toBe(false);
    expect(isDownloadSourceUrl("magnet:?dn=archive")).toBe(false);
  });
});
