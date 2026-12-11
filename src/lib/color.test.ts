import { describe, expect, it } from "vitest";
import { contrast, onColor } from "./color";
import { PALETTE } from "./palette";

describe("subject colors", () => {
  it("computes WCAG contrast", () => {
    expect(contrast("#ffffff", "#000000")).toBeCloseTo(21, 1);
    expect(contrast("#777777", "#ffffff")).toBeCloseTo(4.48, 2);
  });

  it.each(PALETTE)("puts readable text on %s", (color) => {
    expect(contrast(onColor(color), color)).toBeGreaterThanOrEqual(4);
  });

  it("picks white on dark colors and dark on light ones", () => {
    expect(onColor("#1a2c57")).toBe("#ffffff");
    expect(onColor("#84cc16")).toBe("#18181b");
    expect(onColor("not a color")).toBe("#ffffff");
  });
});
