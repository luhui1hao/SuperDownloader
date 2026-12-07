import { describe, expect, it } from "vitest";
import {
  nextThemeMode,
  normalizeThemeMode,
  resolveEffectiveTheme,
  themeLabel,
} from "./theme";

describe("theme helpers", () => {
  it("normalizes unknown theme values to system", () => {
    expect(normalizeThemeMode("dark")).toBe("dark");
    expect(normalizeThemeMode("light")).toBe("light");
    expect(normalizeThemeMode("system")).toBe("system");
    expect(normalizeThemeMode("")).toBe("system");
    expect(normalizeThemeMode("invalid")).toBe("system");
  });

  it("resolves effective theme from mode and OS preference", () => {
    expect(resolveEffectiveTheme("dark", false)).toBe("dark");
    expect(resolveEffectiveTheme("light", true)).toBe("light");
    expect(resolveEffectiveTheme("system", true)).toBe("dark");
    expect(resolveEffectiveTheme("system", false)).toBe("light");
  });

  it("cycles theme modes and returns readable Chinese labels", () => {
    expect(nextThemeMode("system")).toBe("light");
    expect(nextThemeMode("light")).toBe("dark");
    expect(nextThemeMode("dark")).toBe("system");
    expect(themeLabel("dark")).toBe("深色");
  });
});
