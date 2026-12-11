/** Pure helpers of «Об'єднане оцінювання» for the wizard. The arithmetic itself is in Rust. */

type Named = { name: string; shortName: string | null };

const label = (s: Named) => s.shortName || s.name;

/** «ІЗСР 1» + «ІЗСР 2» → «ІЗСР (1+2)»; different disciplines keep both names. */
export function suggestGroupName(a: Named, b: Named): string {
  const split = (s: Named) => /^(.*?)\s*(\d+)$/.exec(label(s));
  const [x, y] = [split(a), split(b)];
  if (x && y && x[1] && x[1].toLowerCase() === y[1].toLowerCase()) return `${x[1]} (${x[2]}+${y[2]})`;
  return `${label(a)} + ${label(b)}`;
}

/** Part 1 and part 2 by name, numbers compared as numbers. */
export function orderParts<T extends Named>(a: T, b: T): [T, T] {
  return label(a).localeCompare(label(b), "uk", { numeric: true }) <= 0 ? [a, b] : [b, a];
}

const round = (n: number) => Math.round(n * 100) / 100;

export const otherMax = (max: number | null): number | null =>
  max !== null && max > 0 && max < 100 ? round(100 - max) : null;

export function maximaProblem(a: number | null, b: number | null): "empty" | "sum" | null {
  if (a === null || b === null || a <= 0 || b <= 0) return "empty";
  return Math.abs(a + b - 100) < 1e-9 ? null : "sum";
}
