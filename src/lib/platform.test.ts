import { describe, expect, it } from "vitest";
import { detectPlatform } from "./platform";

describe("detectPlatform", () => {
  it("recognizes Zhihu answer links", () => {
    const platform = detectPlatform(
      "https://www.zhihu.com/question/641916009/answer/2062868869061021729"
    );

    expect(platform.id).toBe("zhihu");
    expect(platform.name).toBe("知乎");
  });
});
