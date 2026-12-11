import { formatCount, t } from "@/i18n/uk";
import { formatShortDay, isoToKyiv, kyivDate } from "./date";
import type { Exam, ExamKind, Subject } from "./types";

export const kindLabel = (k: ExamKind) => t(`session.kind.${k}`);

/** The pill of an entry: a retake comes without a type, so it is named for what it is. */
export const eventLabel = (e: Exam) => (e.retake && e.kind === "unknown" ? t("session.retake") : kindLabel(e.kind));

export interface ExamDay {
  /** Kyiv date "YYYY-MM-DD", or null for exams whose date could not be read. */
  date: string | null;
  items: Exam[];
}

/** Groups exams by Kyiv date (earliest first); unreadable dates go last. Input order is kept inside a day. */
export function groupExamsByDate(exams: Exam[]): ExamDay[] {
  const days = new Map<string, Exam[]>();
  const unknown: Exam[] = [];
  for (const e of [...exams].sort(byStart)) {
    if (!e.startsAt) { unknown.push(e); continue; }
    const d = kyivDate(e.startsAt);
    days.set(d, [...(days.get(d) ?? []), e]);
  }
  const out: ExamDay[] = [...days].map(([date, items]) => ({ date, items }));
  if (unknown.length) out.push({ date: null, items: unknown });
  return out;
}

function byStart(a: Exam, b: Exam): number {
  if (!a.startsAt || !b.startsAt) return a.startsAt ? -1 : b.startsAt ? 1 : 0;
  return a.startsAt.localeCompare(b.startsAt);
}

/** "12:20", or "" when the API gave only a date. */
export function examTime(e: Exam): string {
  return e.startsAt && e.hasTime ? isoToKyiv(e.startsAt).time : "";
}

/** "пт, 12.12" / the raw text when the date is unknown: the day alone, for lists not grouped by day. */
export function examDay(e: Exam): string {
  return e.startsAt ? formatShortDay(e.startsAt) : e.dateRaw || t("session.dateUnknown");
}

/** "пт, 12.12 12:20" / "пт, 12.12" / the raw text when the date is unknown. */
export function examWhen(e: Exam): string {
  if (!e.startsAt) return e.dateRaw || t("session.dateUnknown");
  return e.hasTime ? `${formatShortDay(e.startsAt)} ${examTime(e)}` : formatShortDay(e.startsAt);
}

/** "сьогодні" / "завтра" / "через 3 дні" (from the Kyiv day count computed in Rust). */
export function countdown(daysLeft: number | null): string {
  if (daysLeft === null) return "";
  if (daysLeft < 0) return t("session.past");
  if (daysLeft === 0) return t("session.today");
  if (daysLeft === 1) return t("session.tomorrow");
  return t("session.inDays", { count: formatCount(daysLeft, "days") });
}

export function subjectLabel(e: Exam, subject: Pick<Subject, "name" | "shortName"> | undefined): string {
  return subject?.shortName || subject?.name || e.shortName || e.discipline;
}

/** Heading of an exam row: the full name, once (the color stripe already marks the subject). */
export function examTitle(e: Exam, subject: Pick<Subject, "name"> | undefined): string {
  return subject?.name || e.discipline;
}

/** «Екзамен з АСД через 3 дні, 12:20, ауд. 304» */
export function examLine(e: Exam, subject: Pick<Subject, "name" | "shortName"> | undefined): string {
  const head = t("session.line", {
    kind: eventLabel(e),
    subject: subjectLabel(e, subject),
    when: countdown(e.daysLeft),
  });
  return [head, examTime(e), e.room ? t("session.room", { room: e.room }) : ""].filter(Boolean).join(", ");
}

/** Heading of the card on «Сьогодні»: «екзамен» only when that is what is next. */
export const nextExamTitle = (e: Exam) => t(e.kind === "exam" ? "session.todayTitle" : "session.todayTitleOther");

/** The nearest active exam that is still ahead. */
export function nextExam(exams: Exam[], nextId: number | null): Exam | undefined {
  return exams.find((e) => e.id === nextId);
}

/** Disciplines of exams that have no subject (for the «без предмета» banner), unique, in order. */
export function unboundExamDisciplines(exams: Exam[]): string[] {
  return [...new Set(exams.filter((e) => e.subjectId === null && e.status === "active").map((e) => e.discipline))];
}
