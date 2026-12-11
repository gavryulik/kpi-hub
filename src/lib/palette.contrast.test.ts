/** The theme tokens in index.css must stay readable (WCAG AA) on both themes. */
import { describe, expect, it } from "vitest";
// @ts-expect-error no @types/node in the app's tsconfig; vitest empties imported CSS, so the file is read
import { readFileSync } from "node:fs";
import indexHtml from "../../index.html?raw";
import { contrast } from "./color";

const indexCss: string = readFileSync("src/index.css", "utf8");

function tokens(selector: ":root" | ".dark"): Record<string, string> {
  const block = new RegExp(`^${selector.replace(".", "\\.")} \\{([^}]*)\\}`, "m").exec(indexCss)![1];
  return Object.fromEntries([...block.matchAll(/--([\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]));
}

/** `color` painted with `alpha` over `under`, as Tailwind's `bg-x/12` does. */
const tint = (color: string, under: string, alpha: number) =>
  "#" + [1, 3, 5].map((i) =>
    Math.round(parseInt(color.slice(i, i + 2), 16) * alpha + parseInt(under.slice(i, i + 2), 16) * (1 - alpha))
      .toString(16).padStart(2, "0")).join("");

const TEXT_PAIRS = [
  ["foreground", ["background", "card", "popover", "muted", "sidebar", "sidebar-accent"]],
  ["muted-foreground", ["background", "card", "popover", "muted", "sidebar"]],
  ["primary-foreground", ["primary"]],
] as const;
const STATUS = ["brand", "success", "teal", "lime", "warning", "orange", "info", "violet", "destructive"];

describe.each([":root", ".dark"] as const)("theme %s", (selector) => {
  const t = tokens(selector);

  it.each(TEXT_PAIRS.flatMap(([fg, bgs]) => bgs.map((bg) => [fg, bg])))("%s on %s", (fg, bg) => {
    expect(contrast(t[fg], t[bg])).toBeGreaterThanOrEqual(4.5);
  });

  it.each(STATUS)("%s as text, plain and on its own tint", (name) => {
    for (const under of [t.background, t.card, t.popover]) {
      expect(contrast(t[name], under)).toBeGreaterThanOrEqual(4.5);
      expect(contrast(t[name], tint(t[name], under, 0.12))).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("is also the background of index.html before the styles load", () => {
    const rule = selector === ":root" ? /html \{ background: (#\w+)/ : /html\.dark \{ background: (#\w+)/;
    expect(rule.exec(indexHtml)![1]).toBe(t.background);
  });
});
