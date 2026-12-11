// «Поділитися РСО» for several subjects and the import of such a set: what the dialogs decide,
// kept apart from them so that it can be tested.
import { formatCount, t } from "@/i18n/uk";
import type { RsoCandidate, RsoChoice, RsoEntry, SubjectStats } from "./types";

/** File name without the extension: «РСО ХХ-61 (5 предметів)», or without the group when none is set. */
export function shareFileName(group: string, count: number): string {
  const n = formatCount(count, "subjectsCount");
  return group.trim() ? t("rso.fileName", { group: group.trim(), count: n }) : t("rso.fileNameNoGroup", { count: n });
}

export const canPick = (c: RsoCandidate) => c.state === "ready";

/** What is ticked when the list opens: the current subject, if it can be shared in a set. */
export function initialPicks(candidates: RsoCandidate[], currentId: number): number[] {
  return candidates.some((c) => c.subjectId === currentId && canPick(c)) ? [currentId] : [];
}

/** «Обрати всі»: every subject that can be shared, in the order of the list. */
export const pickAll = (candidates: RsoCandidate[]) => candidates.filter(canPick).map((c) => c.subjectId);

/** The ticked ids in the order of the list (that is the order in the file). */
export function orderedPicks(candidates: RsoCandidate[], picked: number[]): number[] {
  return candidates.filter((c) => canPick(c) && picked.includes(c.subjectId)).map((c) => c.subjectId);
}

// ---------------------------------------------------------------- import of a set

/** What the target already has: its rules (or works) are replaced. */
export type Conflict = "rso" | "works" | null;

export function conflictOf(stats: SubjectStats | undefined): Conflict {
  if (!stats) return null;
  if (stats.rso) return "rso";
  return stats.works.total > 0 ? "works" : null;
}

export interface BundleRow {
  index: number;
  title: string;
  /** The entry has no errors and can be applied. */
  valid: boolean;
  targetId: number | null;
  include: boolean;
}

/**
 * One row per entry. A row is ticked when its entry is fine and a subject was found for it, and
 * that subject has nothing to replace; rows that would replace something wait for a tick.
 */
export function initialRows(entries: RsoEntry[], matches: (number | null)[], stats: Record<number, SubjectStats>): BundleRow[] {
  return entries.map((e, index) => {
    const valid = e.package !== null;
    const targetId = valid ? matches[index] ?? null : null;
    return { index, title: e.title, valid, targetId, include: targetId !== null && conflictOf(stats[targetId]) === null };
  });
}

/** Subjects other ticked rows already go to: a subject takes one set of rules. */
export function takenBy(rows: BundleRow[], index: number): number[] {
  return rows.filter((r) => r.index !== index && r.include && r.targetId !== null).map((r) => r.targetId as number);
}

/** Choosing a subject for a row (or «Пропустити»): the row is ticked unless it is skipped. */
export function retarget(rows: BundleRow[], index: number, targetId: number | null): BundleRow[] {
  return rows.map((r) => (r.index === index ? { ...r, targetId, include: targetId !== null } : r));
}

export function toggle(rows: BundleRow[], index: number, include: boolean): BundleRow[] {
  return rows.map((r) => (r.index === index ? { ...r, include: include && r.valid && r.targetId !== null } : r));
}

/** «Обрати всі» / «Зняти всі»: only rows that can be applied are ticked. */
export function setAll(rows: BundleRow[], include: boolean): BundleRow[] {
  const used: number[] = [];
  return rows.map((r) => {
    const can = include && r.valid && r.targetId !== null && !used.includes(r.targetId);
    if (can) used.push(r.targetId as number);
    return { ...r, include: can };
  });
}

export function choicesOf(rows: BundleRow[]): RsoChoice[] {
  return rows.filter((r) => r.include && r.valid && r.targetId !== null).map((r) => ({ index: r.index, subjectId: r.targetId as number }));
}

/** Ticked rows that would replace rules or works. */
export function conflicts(rows: BundleRow[], stats: Record<number, SubjectStats>): BundleRow[] {
  return rows.filter((r) => r.include && r.targetId !== null && conflictOf(stats[r.targetId]) !== null);
}
