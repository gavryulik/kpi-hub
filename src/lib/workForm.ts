/**
 * «Нова робота»: the chosen РСО element defines the work. Pure rules of the form; which element a
 * work without an explicit link counts for is decided in Rust (`match_rso_item`).
 */
import { emptySlotNumbers, usedNumbers, workKindFor } from "./grading";
import type { GradingItemSummary, Kind } from "./types";

/** Values of the «Елемент РСО» field besides item ids. */
export const AUTO = "auto";
export const DETACHED = "detached";

export interface WorkDraft {
  rsoItem: string;
  kind: Kind;
  number: string;
  title: string;
  /** The topic put in by the form; while `title` equals it, another element may replace it. */
  autoTitle: string;
}

/** «Семінар 3» → 3, «МКР 1.2» → 2; a range («Лабораторні 1–3») names no single number. */
export function nameNumber(name: string): number | null {
  if (/\d\s*[-–—]\s*\d+\s*$/.test(name)) return null;
  const m = /(\d+)\s*$/.exec(name);
  return m && Number(m[1]) >= 1 ? Number(m[1]) : null;
}

/**
 * Numbers for the free slots of an item. A one-work item named with a number gets that number —
 * unless it is taken or another item of the kind has the same one; otherwise the item's range.
 */
export function slotNumbers(item: GradingItemSummary, items: GradingItemSummary[], used: number[]): number[] {
  const byRange = emptySlotNumbers(item, used);
  const named = item.count === 1 && byRange.length === 1 ? nameNumber(item.name) : null;
  if (named === null || used.includes(named)) return byRange;
  const kind = workKindFor(item.kind);
  const shared = items.some((x) => x.id !== item.id && workKindFor(x.kind) === kind && nameNumber(x.name) === named);
  return shared ? byRange : [named];
}

type Work = { kind: string; number: number | null };

/** What a work of this element looks like; `works` are the subject's other works. */
function fromItem(item: GradingItemSummary, items: GradingItemSummary[], works: Work[]) {
  const kind = workKindFor(item.kind);
  const filled = item.slots.filter((s) => s.assignmentId !== null).length;
  // «Інше» works are not numbered
  const used = usedNumbers(works, kind);
  const number = kind === "other"
    ? ""
    : String(slotNumbers(item, items, used)[0] ?? Math.max(item.firstNumber + item.count - 1, ...used) + 1);
  const name = kind === "other" && item.count > 1 ? `${item.name} ${filled + 1}` : item.name;
  // no topic: only «Інше» (not numbered) is told apart by the name of its element
  const title = kind === "other" ? name : "";
  return { kind, number, title };
}

export function selectItem(draft: WorkDraft, value: string, items: GradingItemSummary[], works: Work[]): WorkDraft {
  const own = draft.title.trim() === "" || draft.title === draft.autoTitle;
  const item = items.find((i) => i.id === value);
  if (!item) return { ...draft, rsoItem: value, title: own ? "" : draft.title, autoTitle: "" };
  const { kind, number, title } = fromItem(item, items, works);
  return { rsoItem: value, kind, number, title: own ? title : draft.title, autoTitle: title };
}

/** A new work whose type or number was changed by hand is linked by them again. */
export function editKindOrNumber(draft: WorkDraft, patch: Partial<Pick<WorkDraft, "kind" | "number">>, isNew: boolean): WorkDraft {
  const rsoItem = isNew && draft.rsoItem !== DETACHED ? AUTO : draft.rsoItem;
  return { ...draft, ...patch, rsoItem };
}

/** The first element still without a work; a bonus or an exam is never assumed. */
export const defaultItem = (items: GradingItemSummary[]) =>
  items.find((i) => i.kind !== "bonus" && i.kind !== "exam" && i.slots.some((s) => s.assignmentId === null));

export function pointsError(points: string, max: number | null): "over" | "negative" | null {
  if (points.trim() === "") return null;
  const v = Number(points);
  if (v < 0) return "negative";
  return max !== null && v > max ? "over" : null;
}
