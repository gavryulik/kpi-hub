import { formatCount, t, uk } from "@/i18n/uk";
import { formatShortDay, formatTimeLeft, isoToKyiv } from "./date";
import type { Lesson, Occurrence } from "./types";

export const PAIR_MINUTES = 95;
/** Standard KPI pair start times. */
export const STANDARD_SLOTS = ["08:30", "10:25", "12:20", "14:15", "16:10", "18:05", "20:00"];

const pad = (n: number) => String(n).padStart(2, "0");

export function addMinutes(hhmm: string, minutes: number): string {
  const [h, m] = hhmm.split(":").map(Number);
  const total = (((h * 60 + m + minutes) % 1440) + 1440) % 1440;
  return `${pad(Math.floor(total / 60))}:${pad(total % 60)}`;
}

export const lessonEnd = (start: string) => addMinutes(start, PAIR_MINUTES);

/** Calendar arithmetic on "YYYY-MM-DD" strings (no time zones involved). */
export function addDays(date: string, n: number): string {
  const [y, m, d] = date.split("-").map(Number);
  const t = new Date(Date.UTC(y, m - 1, d + n));
  return `${t.getUTCFullYear()}-${pad(t.getUTCMonth() + 1)}-${pad(t.getUTCDate())}`;
}

/** Monday of the week to show: the current week, or the next one when the other parity is picked. */
export function weekMonday(currentMonday: string, currentWeek: 1 | 2 | null, selected: 1 | 2): string {
  return currentWeek === null || selected === currentWeek ? currentMonday : addDays(currentMonday, 7);
}

const STOP_WORDS = new Set(["та", "і", "й", "з", "із", "зі", "в", "у", "на", "до", "для", "по", "о", "а"]);

/** Subject name suggestion: the discipline name up to the first ". " (drops "Частина 1. …"). */
export function suggestSubjectName(discipline: string): string {
  return discipline.split(/\.\s/)[0].trim();
}

/** "Алгоритми та структури даних. Частина 1" → "АСД"; "Фізика" → "Фізика"; "Програмування" → "Прог". */
export function suggestShortName(discipline: string): string {
  const words = suggestSubjectName(discipline)
    .replace(/[(),]/g, " ")
    .split(/\s+/)
    .filter((w) => w && !STOP_WORDS.has(w.toLowerCase()));
  if (words.length >= 2) return words.slice(0, 4).map((w) => w[0].toUpperCase()).join("");
  const w = words[0] ?? "";
  // a hyphenated word: the first letters of its parts, never a cut that ends in «-» (BUG-03)
  const parts = w.split(/[-–—]/).filter(Boolean);
  if (parts.length >= 2) return parts.slice(0, 4).map((p) => p[0].toUpperCase()).join("");
  return w.length <= 6 ? w : w.slice(0, 4);
}

export type EmptySchedule = "noGroup" | "unknownGroup" | "notLoaded" | "notPublished" | "allHidden";

/**
 * Why there are no classes to show. `kpiLessons` counts the downloaded ones, hidden included.
 * `groupName` is the group typed in the profile: a name without an id is a group the KPI
 * schedule does not know (kept after «Продовжити» in the onboarding).
 */
export function emptySchedule(
  view: { meta: { groupId: number | null; fetchedAt: string | null }; kpiLessons: number },
  groupId: number | null,
  groupName = "",
): EmptySchedule {
  if (!groupId) return groupName.trim() ? "unknownGroup" : "noGroup";
  if (view.meta.groupId !== groupId || !view.meta.fetchedAt) return "notLoaded";
  return view.kpiLessons > 0 ? "allHidden" : "notPublished";
}

/** Discipline names from the schedule that are not bound to any subject yet. */
export function unboundDisciplines(lessons: Lesson[]): string[] {
  return [...new Set(lessons.filter((l) => l.subjectId === null).map((l) => l.name))].sort((a, b) =>
    a.localeCompare(b, "uk"),
  );
}

export const isOngoing = (o: Occurrence, now: number) => Date.parse(o.startsAt) <= now && now < Date.parse(o.endsAt);
export const isOver = (o: Occurrence, now: number) => Date.parse(o.endsAt) <= now;

export function isValidUrl(s: string): boolean {
  return /^https?:\/\/\S+$/i.test(s.trim());
}

// ---- "Сьогодні" pair card ----

/**
 * Countdown text for the current/next class card:
 * "лишилось 40 хв" · "через 25 хв" · "завтра о 08:30" · "пн, 07.12 о 08:30".
 */
export function pairTimer(occ: Occurrence, ongoing: boolean, now: number): string {
  if (ongoing) return t("today.timer.ongoing", { left: formatTimeLeft(Date.parse(occ.endsAt) - now) });
  const today = isoToKyiv(new Date(now).toISOString()).date;
  if (occ.date === today) return t("today.timer.soon", { left: formatTimeLeft(Date.parse(occ.startsAt) - now) });
  if (occ.date === addDays(today, 1)) return t("today.timer.tomorrow", { time: occ.lesson.start });
  return t("today.timer.later", { day: formatShortDay(occ.startsAt), time: occ.lesson.start });
}

const dayMonthFmt = new Intl.DateTimeFormat("uk-UA", { timeZone: "UTC", day: "numeric", month: "long" });

/**
 * Title of the block with the nearest day's classes: «Завтра» for tomorrow, otherwise
 * «У понеділок, 7 грудня». `date` is a Kyiv calendar date ("YYYY-MM-DD"); noon UTC keeps the
 * weekday and the day of the month the same in any time zone.
 */
export function upcomingDayHeading(date: string, daysAhead: number): string {
  if (daysAhead === 1) return t("today.tomorrow");
  const at = new Date(`${date}T12:00:00Z`);
  const weekday = uk.today.weekdaysAccusative[at.getUTCDay()];
  return t("today.dayHeading", { weekday, date: dayMonthFmt.format(at) });
}

/** «3 пари» next to a day title. */
export const pairsCountText = (n: number): string => formatCount(n, "pairs");
