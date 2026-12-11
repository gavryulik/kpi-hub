import { describe, expect, it } from "vitest";
import { SUPPORT_JAR_URL } from "@/config/support";
import { jarUrl } from "./support";

describe("the support link", () => {
  it("is the author's monobank jar", () => {
    expect(jarUrl(SUPPORT_JAR_URL)).toBe("https://send.monobank.ua/jar/6YL76QLgbK");
  });
  it("hides the block when empty or not https", () => {
    for (const bad of ["", "  ", "http://example.com", "javascript:alert(1)", "https://"]) expect(jarUrl(bad)).toBeNull();
  });
});
