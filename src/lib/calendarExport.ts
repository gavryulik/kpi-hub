import { kyivDate } from "@/lib/date";
import { addDays } from "@/lib/schedule";
import type { Exam } from "@/lib/types";

/** Minutes before a class; null is «Без нагадування». Same list as `LESSON_REMINDERS` in src-tauri/src/schedule/ics.rs. */
export const LESSON_REMINDERS = [null, 5, 10, 15, 30, 60] as const;
export type LessonReminder = (typeof LESSON_REMINDERS)[number];
export const DEFAULT_REMINDER: LessonReminder = 10;
/** Without a session schedule the classes run this many weeks ahead. */
export const FALLBACK_WEEKS = 16;
/** The farthest end the app accepts (`MAX_DAYS` in ics.rs). */
export const MAX_DAYS = 366;

/** Select value of a reminder and back: "none" for no reminder. */
export const reminderKey = (r: LessonReminder) => (r === null ? "none" : String(r));
export function reminderFromKey(key: string): LessonReminder {
  const i = LESSON_REMINDERS.findIndex((r) => reminderKey(r) === key);
  return i < 0 ? DEFAULT_REMINDER : LESSON_REMINDERS[i];
}

/**
 * Last day of the exported classes: the day before the session starts (its first active entry after
 * today), otherwise 16 weeks from today. `today` is a Kyiv date, "YYYY-MM-DD".
 */
export function defaultUntil(today: string, exams: readonly Exam[] | null | undefined): string {
  const first = (exams ?? [])
    .filter((e) => e.status === "active" && e.startsAt)
    .map((e) => kyivDate(e.startsAt!))
    .filter((d) => d > today)
    .sort()[0];
  return first ? addDays(first, -1) : addDays(today, FALLBACK_WEEKS * 7);
}
