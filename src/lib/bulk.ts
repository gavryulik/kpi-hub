/** «ПР 1-5»: reading the range template and planning what to create. Pure functions. */

export const MAX_BULK = 30;

export type ParsedRange =
  | { status: "none" | "reversed" | "tooMany" }
  | { status: "ok"; prefix: string; numbers: number[] };

// a prefix with at least one letter, then «from-to» (hyphen or dash) at the very end
const TEMPLATE = /^(.*?\p{L}(?:.*?\D)??)\s*(\d{1,4})\s*[-‐‑–—]\s*(\d{1,4})$/u;

export function parseRange(text: string): ParsedRange {
  const m = TEMPLATE.exec(text.trim());
  if (!m) return { status: "none" };
  const [from, to] = [Number(m[2]), Number(m[3])];
  if (from < 1) return { status: "none" };
  if (from > to) return { status: "reversed" };
  if (to - from + 1 > MAX_BULK) return { status: "tooMany" };
  return { status: "ok", prefix: m[1].trim(), numbers: Array.from({ length: to - from + 1 }, (_, i) => from + i) };
}

const ALIASES: Record<string, string[]> = {
  practical: ["пр", "прак", "практ", "пз", "практична", "практичні", "практичнаробота"],
  lab: ["лаб", "лр", "лабораторна", "лабораторні", "лабораторнаробота", "лабробота"],
  test: ["кр", "мкр", "контрольна", "контрольні", "контрольнаробота"],
  rgr: ["ргр"],
  coursework: ["кп", "курсова"],
  exam: ["екзамен", "іспит"],
  bonus: ["бонус"],
};

/** The work kind an abbreviation stands for, or null for the user's own wording. */
export function kindFromPrefix(prefix: string): "practical" | "lab" | "test" | "rgr" | "coursework" | "exam" | "bonus" | null {
  const key = prefix.toLowerCase().replace(/[\s.№#]/g, "");
  const hit = Object.entries(ALIASES).find(([, list]) => list.includes(key));
  return (hit?.[0] as ReturnType<typeof kindFromPrefix>) ?? null;
}

/** Spellings that say no more than the kind's own label («МКР» is a modular test: it says more). */
export function kindAliases(kind: string): string[] {
  const more: Record<string, string[]> = { practical: ["практичнезаняття"], coursework: ["курсоваробота"], other: ["інше"] };
  return [...(ALIASES[kind] ?? []), ...(more[kind] ?? [])].filter((a) => a !== "мкр");
}

/** Names that differ only in case or spaces are the same name (kept in step with grading/bulk.rs). */
export const nameKey = (name: string) => name.toLowerCase().replace(/\s+/g, "");

export type BulkEntry = { name: string; number: number | null; title: string };

/**
 * `mode: "works"` plans works (each gets its own РСО item), `"items"` plans РСО items only.
 * Anything the subject already has is skipped.
 */
export function planBulk({ prefix, numbers, kind, mode, works, itemNames }: {
  prefix: string;
  numbers: readonly number[];
  kind: string;
  mode: "works" | "items";
  works: readonly { kind: string; number: number | null; title: string }[];
  itemNames: readonly string[];
}): { entries: BulkEntry[]; skipped: string[] } {
  const taken = new Set(itemNames.map(nameKey));
  if (mode === "works") for (const w of works) if (w.title.trim()) taken.add(nameKey(w.title));
  const used = new Set(works.filter((w) => w.kind === kind && w.number !== null).map((w) => w.number as number));
  // «ПР» for practicals: the number alone identifies the work
  const ownKind = kindFromPrefix(prefix) === kind;

  const skipped: string[] = [];
  const kept: { n: number; name: string }[] = [];
  for (const n of numbers) {
    const name = `${prefix} ${n}`;
    if (taken.has(nameKey(name)) || (mode === "works" && ownKind && used.has(n))) skipped.push(name);
    else kept.push({ n, name });
  }
  if (mode === "items" || kind === "other") {
    return { entries: kept.map(({ name }) => ({ name, number: null, title: name })), skipped };
  }
  // free numbers are kept as written; the rest take the first free ones
  const numberOf = new Map<number, number>();
  for (const { n } of kept) if (!used.has(n)) numberOf.set(n, n);
  const busy = new Set([...used, ...numberOf.values()]);
  for (const { n } of kept) {
    if (numberOf.has(n)) continue;
    let free = 1;
    while (busy.has(free)) free++;
    busy.add(free);
    numberOf.set(n, free);
  }
  return {
    entries: kept.map(({ n, name }) => {
      const number = numberOf.get(n)!;
      // a work has no topic of its own making: the template names the РСО item, not a topic
      return { name, number, title: "" };
    }),
    skipped,
  };
}
