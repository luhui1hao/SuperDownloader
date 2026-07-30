import { describe, expect, it } from "vitest";
import { detectPlatform, isDownloadSourceUrl } from "./platform";

describe("detectPlatform", () => {
  it("recognizes Zhihu answer links", () => {
    const platform = detectPlatform(
      "https://www.zhihu.com/question/641916009/answer/2062868869061021729"
    );

    expect(platform.id).toBe("zhihu");
    expect(platform.name).toBe("知乎");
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
