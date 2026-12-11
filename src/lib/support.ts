/** The jar link the support block opens, or null (the block is hidden). Only https. */
export function jarUrl(url: string): string | null {
  const u = url.trim();
  try { return new URL(u).protocol === "https:" ? u : null; } catch { return null; }
}
