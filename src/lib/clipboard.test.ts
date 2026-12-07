import { describe, expect, it, vi } from "vitest";
import { extractAllUrls, readClipboardUrl, writeClipboardText } from "@/lib/clipboard";

describe("readClipboardUrl", () => {
  it("returns a valid trimmed URL", async () => {
    const reader = vi.fn().mockResolvedValue("  https://example.com/video  ");

    await expect(readClipboardUrl(reader)).resolves.toBe(
      "https://example.com/video"
    );
  });

  it("extracts a URL embedded in Douyin share text", async () => {
    const reader = vi.fn().mockResolvedValue(
      "0.05 复制打开抖音，看看【无双的作品】这里不让开车，何况才走了不到3公里 # 糟糕是心动... https://v.douyin.com/WEzBK9aT4lA/ :4pm k@P.xS EuS:/ 09/13"
    );

    await expect(readClipboardUrl(reader)).resolves.toBe(
      "https://v.douyin.com/WEzBK9aT4lA/"
    );
  });

  it("extracts a URL from Xiaohongshu PC and mobile share text", async () => {
    const pcShare =
      "59 【北美大豆包的荣誉要易主了🥳 - AI情报站 | 小红书 - 你的生活兴趣社区】 😆 7run84owddz9eNK 😆 https://www.xiaohongshu.com/discovery/item/6b0ce4b9000000001802b3ed?source=webshare&xhsshare=pc_web&xsec_token=ABxiiYl4lVePB8kODhmfOUGDUumu7cbgdQCR3V1UBnfV4=&xsec_source=pc_share";
    await expect(readClipboardUrl(vi.fn().mockResolvedValue(pcShare))).resolves.toBe(
      "https://www.xiaohongshu.com/discovery/item/6b0ce4b9000000001802b3ed?source=webshare&xhsshare=pc_web&xsec_token=ABxiiYl4lVePB8kODhmfOUGDUumu7cbgdQCR3V1UBnfV4=&xsec_source=pc_share"
    );

    const mobileShare =
      "快来看这条笔记 http://xhslink.com/a/abc123，复制本条信息，打开【小红书】App查看精彩内容！";
    await expect(readClipboardUrl(vi.fn().mockResolvedValue(mobileShare))).resolves.toBe(
      "http://xhslink.com/a/abc123"
    );
  });

  it("extracts a magnet link", async () => {
    const magnet =
      "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=archive";
    const reader = vi.fn().mockResolvedValue(`Download: ${magnet}`);

    await expect(readClipboardUrl(reader)).resolves.toBe(magnet);
  });

  it("reports clipboard read failures instead of silently doing nothing", async () => {
    const reader = vi.fn().mockRejectedValue(new Error("permission denied"));

    await expect(readClipboardUrl(reader)).rejects.toThrow(
      "无法读取剪贴板，请检查应用权限"
    );
  });

  it.each([
    ["", "剪贴板中没有内容"],
    ["not a URL", "剪贴板内容中没有有效链接"],
  ])("reports unusable clipboard content", async (value, message) => {
    const reader = vi.fn().mockResolvedValue(value);

    await expect(readClipboardUrl(reader)).rejects.toThrow(message);
  });
});

describe("writeClipboardText", () => {
  it("writes a trimmed task URL", async () => {
    const writer = vi.fn().mockResolvedValue(undefined);

    await writeClipboardText("  magnet:?xt=urn:btih:fixture  ", writer);

    expect(writer).toHaveBeenCalledWith("magnet:?xt=urn:btih:fixture");
  });

  it("reports clipboard write failures", async () => {
    const writer = vi.fn().mockRejectedValue(new Error("permission denied"));

    await expect(writeClipboardText("https://example.com", writer)).rejects.toThrow(
      "无法复制链接，请检查应用权限"
    );
  });

  it("rejects empty text", async () => {
    const writer = vi.fn();

    await expect(writeClipboardText("   ", writer)).rejects.toThrow(
      "没有可复制的链接"
    );
    expect(writer).not.toHaveBeenCalled();
  });
});

describe("extractAllUrls", () => {
  it("extracts and deduplicates multiple HTTP and magnet URLs from mixed text", () => {
    const text = `
      视频1：https://www.youtube.com/watch?v=dQw4w9WgXcQ，
      视频2：(https://www.bilibili.com/video/BV1xx411c7mD)
      重复：https://www.youtube.com/watch?v=dQw4w9WgXcQ
      磁力：magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567
    `;
    expect(extractAllUrls(text)).toEqual([
      "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
      "https://www.bilibili.com/video/BV1xx411c7mD",
      "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
    ]);
  });
});
