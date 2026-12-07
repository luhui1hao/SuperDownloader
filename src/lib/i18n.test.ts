import { describe, expect, it } from "vitest";
import { normalizeLocale, translate } from "./i18n";

describe("i18n helpers", () => {
  it("normalizes unknown locale strings to zh-CN", () => {
    expect(normalizeLocale("en-US")).toBe("en-US");
    expect(normalizeLocale("zh-CN")).toBe("zh-CN");
    expect(normalizeLocale("")).toBe("zh-CN");
    expect(normalizeLocale("ja-JP")).toBe("zh-CN");
  });

  it("translates keys and interpolates parameters in both locales", () => {
    expect(translate("zh-CN", "nav.subscriptions")).toBe("订阅");
    expect(translate("en-US", "nav.subscriptions")).toBe("Subscriptions");
    expect(translate("zh-CN", "tasks.activeCount", { count: 3 })).toBe("3 个进行中");
    expect(translate("en-US", "tasks.activeCount", { count: 3 })).toBe("3 active");
  });
});
