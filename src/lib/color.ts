/** Readability of the user's subject colors on both themes. */

const WHITE = "#ffffff";
const DARK = "#18181b";

function luminance(hex: string): number | null {
  const m = /^#([0-9a-f]{6})$/i.exec(hex);
  if (!m) return null;
  const [r, g, b] = [0, 2, 4].map((i) => {
    const c = parseInt(m[1].slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast ratio of two `#rrggbb` colors. */
export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a) ?? 0, luminance(b) ?? 0].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** Text / icon color on top of a subject color: white or near-black, whichever reads better. */
export function onColor(background: string): string {
  if (luminance(background) === null) return WHITE;
  return contrast(WHITE, background) >= contrast(DARK, background) ? WHITE : DARK;
}

/**
 * A subject color as a stripe, dot or bar on the page: slightly deepened on the light theme
 * (lime and amber would fade away), unchanged on the dark one. See `--subject-strength`.
 */
export const subjectFill = (color: string) => `color-mix(in oklab, ${color} var(--subject-strength), var(--foreground))`;
