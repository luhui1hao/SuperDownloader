import { describe, expect, it, vi } from "vitest";
import { readClipboardUrl, writeClipboardText } from "@/lib/clipboard";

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
