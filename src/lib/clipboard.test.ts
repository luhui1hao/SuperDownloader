import { describe, expect, it, vi } from "vitest";
import { readClipboardUrl } from "@/lib/clipboard";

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
