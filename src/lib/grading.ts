import { formatCount, formatNumber, t } from "@/i18n/uk";
import { workHead } from "./deadlines";
import { topicOf } from "./topic";
import { GRADING_KINDS, type AffectedItem, type BonusMode, type OrphanAction, type ControlType, type GradingItemSummary, type GradingKind, type Kind, type RsoBrief, type Verdict } from "./types";

/** Work kind created for a grading item: the same name as the item kind, every kind has its own. */
export function workKindFor(kind: GradingKind): Kind {
  switch (kind) {
    case "lab": case "practical": case "coursework": case "rgr": case "test": case "exam": case "bonus":
      return kind;
    default:
      return "other";
  }
}

/** Numbered kinds show «Лабораторна №4»; the others are named after their item. */
export const isNumbered = (kind: GradingKind) => workKindFor(kind) !== "other";

/**
 * Numbers for the empty slots of an item. Numbers count per work kind inside a subject, so the
 * free numbers inside the item's own range (firstNumber … firstNumber+count-1) come first — that
 * keeps «Лабораторні 1–3» / «4–6» consistent — then numbers after the highest one of the kind.
 * `usedOfKind` are the numbers of all works of this kind in the subject, whichever item they count for.
 */
export function emptySlotNumbers(
  item: Pick<GradingItemSummary, "firstNumber" | "count" | "slots">,
  usedOfKind: Iterable<number> = [],
): number[] {
  const used = new Set<number>(usedOfKind);
  for (const s of item.slots) if (s.number !== null) used.add(s.number);
  const empties = item.slots.filter((s) => s.assignmentId === null).length;
  const out: number[] = [];
  for (let n = item.firstNumber; out.length < empties && n < item.firstNumber + item.count; n++) {
    if (!used.has(n)) out.push(n);
  }
  let next = Math.max(item.firstNumber + item.count - 1, ...used) + 1;
  while (out.length < empties) out.push(next++);
  return out;
}

type Sized = { kind: GradingKind; count: number; maxPoints: number; bonusMode?: BonusMode };

/** A bonus on top of the 100 is outside the sum; a bonus «inside» (the default) is in it. */
export const isBonusOver = (i: Pick<Sized, "kind" | "bonusMode">) => i.kind === "bonus" && i.bonusMode === "over";

/** The sum of maxima that should be 100. Same rule as `Grading::sum_max` in Rust. */
export function sumMax(items: Sized[]): number {
  return items.filter((i) => !isBonusOver(i)).reduce((s, i) => s + i.count * i.maxPoints, 0);
}

/** «Річний предмет»: the sums of the two semesters, as in the editor («1 семестр: 50 · 2 семестр: 50»). */
export function halfSums(items: (Sized & { semester?: 1 | 2 | null })[]): [number, number] {
  const of = (half: 1 | 2) => sumMax(items.filter((i) => i.semester === half));
  return [of(1), of(2)];
}

/**
 * Turning «Річний предмет» on gives every element a semester: the exam goes to the 2nd (the end of
 * the year), the rest to the 1st. Off: the semesters are dropped.
 */
export function withYearly<G extends { yearly?: boolean; items: { kind: GradingKind; semester?: 1 | 2 | null }[] }>(g: G, on: boolean): G {
  const items = g.items.map((i) => ({ ...i, semester: on ? (i.semester ?? (i.kind === "exam" ? 2 : 1)) : null }));
  return { ...g, yearly: on, items };
}

/** Points before the exam: a bonus inside the 100 counts, one on top does not. */
export function semesterMax(items: Sized[]): number {
  return items.filter((i) => i.kind !== "exam" && !isBonusOver(i)).reduce((s, i) => s + i.count * i.maxPoints, 0);
}

export interface GoalScale {
  earned: number;
  /** The most that can still be reached with the points so far (a bonus on top included). */
  max: number;
  goal: number;
  /** Points still needed for the goal. */
  needed: number;
  achieved: boolean;
  /** The goal is not to the right of `max`. */
  reachable: boolean;
  /** Everything below is 0 to 100: a bonus never stretches the scale past 100. */
  earnedPct: number;
  maxPct: number;
  goalPct: number;
}

/** The numbers behind the bar of the goal calculator: earned, reachable and the goal on one 0-100 scale. */
export function goalScale(earned: number, maxPossible: number, goal: number): GoalScale {
  const pct = (v: number) => Math.min(100, Math.max(0, v));
  const max = Math.max(earned, maxPossible);
  return {
    earned, max, goal,
    needed: Math.max(0, goal - earned) + 0,
    achieved: earned + 1e-9 >= goal,
    reachable: max + 1e-9 >= goal,
    earnedPct: pct(earned), maxPct: pct(max), goalPct: pct(goal),
  };
}

/** The one line of the «Залік» card: «До заліку: 60 балів», «Зараховано» or «Залік недосяжний». */
export function creditLine(credit: { needed: number; achieved: boolean; reachable: boolean }): string {
  if (credit.achieved) return t("grading.card.credited");
  if (!credit.reachable) return t("grading.card.creditUnreachable");
  return t("grading.card.toCredit", { count: formatCount(credit.needed, "points") });
}

/** The one line of the «Допуск» card: «До допуску: N балів», «Допущено» or «Допуск недосяжний». */
export function admissionLine(verdict: Verdict, toGo: number): string {
  switch (verdict) {
    case "admitted_to_exam":
      return t("grading.card.admitted");
    case "not_admitted":
      return t("grading.card.admissionUnreachable");
    case "possible":
      return t("grading.card.toAdmission", { count: formatCount(toGo, "points") });
    default:
      return t("grading.verdict.noAdmission");
  }
}

/** Scale sorted from the highest threshold down (the backend requires this order). */
export function sortedScale<T extends { min: number }>(scale: T[]): T[] {
  return [...scale].sort((a, b) => b.min - a.min);
}

/** Kinds offered for a form of control: a credit has no exam element. */
export function kindsFor(control: ControlType): GradingKind[] {
  return GRADING_KINDS.filter((k) => control !== "credit" || k !== "exam");
}

/** Default admission threshold of an exam: 60% of the semester points. A credit has no admission. */
export function defaultThreshold(items: Sized[]): number {
  return semesterMax(items) * 0.6;
}

/**
 * Status line for the form of control. Credit: «Зараховано · B» or «Потрібно ще N» («Ще не зараховано»
 * with `toGo` 0). Exam: «Допущено до екзамену», «до допуску N балів», «допуск недосяжний».
 */
export function verdictText(verdict: Verdict, _control: ControlType, grade: string | null, toGo: number): string {
  switch (verdict) {
    case "credited":
      return grade ? t("grading.verdict.creditedWithGrade", { grade }) : t("grading.verdict.credited");
    case "admitted_to_exam":
      return t("grading.verdict.admittedToExam");
    case "possible":
      return t("grading.verdict.possible", { count: formatCount(toGo, "points") });
    case "not_credited":
      return toGo > 0 ? t("grading.verdict.creditToGo", { count: formatCount(toGo, "points") }) : t("grading.verdict.notCredited");
    case "no_admission":
      return t("grading.verdict.noAdmission");
    case "not_admitted":
      return t("grading.verdict.notAdmittedExam");
  }
}

/** The same line for a subject's brief numbers («Рейтинг», subject cards). */
export function standingText(rso: RsoBrief): string {
  // points still needed for a credit, while the works can still give them
  const toGo = rso.verdict === "not_credited" ? (rso.maxPossible >= 60 ? rso.toCredit : 0) : rso.toGo;
  return verdictText(rso.verdict, rso.controlType, rso.grade, toGo);
}

export type VerdictTone = "good" | "warn" | "bad";
export const verdictTone = (v: Verdict): VerdictTone =>
  v === "possible" || v === "not_credited" ? "warn" : v === "not_admitted" ? "bad" : "good";

/** Numbers already taken by works of one kind in a subject. */
export function usedNumbers(works: { kind: string; number: number | null }[], kind: Kind): number[] {
  return works.filter((w) => w.kind === kind && w.number !== null).map((w) => w.number as number);
}

const MAX_LISTED = 8;

/** Indent of a work under its element: no-break spaces, `whitespace-pre-line` collapses plain ones. */
const WORK_INDENT = "\u00a0\u00a0\u00a0";

/** The works at stake, listed and counted. */
function worksAtStake(affected: AffectedItem[]): string {
  const lines: { text: string; work: boolean }[] = [];
  for (const a of affected) {
    if (affected.length > 1) {
      lines.push({
        text: a.change === "removed"
          ? t("grading.change.removedLine", { name: a.itemName })
          : t("grading.change.reducedLine", { name: a.itemName, max: a.newCount ?? 0 }),
        work: false,
      });
    }
    for (const w of a.works) {
      const head = workHead(w.kind as Kind, w.number);
      const topic = topicOf(w.kind, w.number, w.title);
      const label = topic && w.kind !== "other" ? `${head} - ${topic}` : w.kind === "other" ? w.title || head : head;
      lines.push({ text: `${WORK_INDENT}${label}${w.points !== null ? ` (${formatNumber(w.points)})` : ""}`, work: true });
    }
  }
  const works = affected.flatMap((a) => a.works);
  const listed = lines.slice(0, MAX_LISTED);
  // «…і ще N» counts the works left out, not the lines (headings are lines too, BUG-07)
  const left = works.length - listed.filter((l) => l.work).length;
  const shown = listed.map((l) => l.text);
  if (left > 0) shown.push(t("grading.change.moreWorks", { count: left }));
  const count = t("grading.change.count", { total: works.length, graded: works.filter((w) => w.points !== null).length });
  return `${shown.join("\n")}\n\n${count}`;
}

/** The question asked before saving rules that remove elements or lower their count. */
export function describeAffected(affected: AffectedItem[]) {
  const one = affected.length === 1 ? affected[0] : null;
  const title = !one
    ? t("grading.change.many")
    : t(one.change === "removed" ? "grading.change.removedOne" : "grading.change.reducedOne", { name: one.itemName });
  return {
    title,
    description: `${worksAtStake(affected)}\n${t("grading.change.hint")}`,
    confirmLabel: t("grading.change.deleteWorks"),
    secondaryLabel: t("grading.change.keepWorks"),
  };
}

/** «Видалити РСО»: works are mentioned (and there is a choice) only when some are linked. */
export function deleteRsoDialog(subjectName: string, affected: AffectedItem[]) {
  const title = t("grading.deleteRsoTitle", { name: subjectName });
  if (affected.length === 0) return { title, description: t("grading.deleteRsoHint") };
  return {
    title,
    description: `${worksAtStake(affected)}\n${t("grading.change.rsoHint")}`,
    confirmLabel: t("grading.change.deleteRsoAndWorks"),
    secondaryLabel: t("grading.change.deleteRsoOnly"),
  };
}

/** What the works get for the button pressed; null = the user backed out. */
export function orphanDecision(choice: "confirm" | "secondary" | "cancel"): OrphanAction | null {
  return choice === "confirm" ? "delete" : choice === "secondary" ? "keep" : null;
}

/**
 * What to ask before a syllabus replaces the rules: a yearly РСО would turn into an ordinary one
 * (without the two semesters), other rules are replaced; no rules - nothing to ask.
 */
export function syllabusWarning(hasRso: boolean, yearly: boolean) {
  if (yearly) return { title: t("syllabus.yearlyTitle"), description: t("syllabus.yearlyHint"), confirmLabel: t("syllabus.yearlyContinue") };
  if (hasRso) return { title: t("syllabus.replaceTitle"), description: t("syllabus.replaceHint"), confirmLabel: t("syllabus.replace") };
  return null;
}
