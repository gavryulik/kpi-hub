import { t } from "../i18n/uk";

export const TZ = "Europe/Kyiv";
const HOUR = 3_600_000;

const partsFmt = new Intl.DateTimeFormat("en-CA", {
  timeZone: TZ, hourCycle: "h23",
  year: "numeric", month: "2-digit", day: "2-digit",
  hour: "2-digit", minute: "2-digit", second: "2-digit",
});
const dateFmt = new Intl.DateTimeFormat("uk-UA", { timeZone: TZ, day: "2-digit", month: "2-digit", year: "numeric" });
const timeFmt = new Intl.DateTimeFormat("uk-UA", { timeZone: TZ, hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
const longDateFmt = new Intl.DateTimeFormat("uk-UA", { timeZone: TZ, weekday: "long", day: "numeric", month: "long" });

function kyivParts(ts: number) {
  const o: Record<string, number> = {};
  for (const p of partsFmt.formatToParts(new Date(ts))) if (p.type !== "literal") o[p.type] = Number(p.value);
  return o;
}

/** Offset of Europe/Kyiv from UTC at the given instant, in ms. */
function offsetMs(ts: number): number {
  const s = Math.floor(ts / 1000) * 1000;
  const p = kyivParts(s);
  return Date.UTC(p.year, p.month - 1, p.day, p.hour, p.minute, p.second) - s;
}

const pad = (n: number) => String(n).padStart(2, "0");

/** Kyiv wall-clock date ("YYYY-MM-DD") + time ("HH:mm") → UTC ISO string. */
export function kyivToIso(date: string, time: string): string {
  const [y, m, d] = date.split("-").map(Number);
  const [h, mi] = time.split(":").map(Number);
  const guess = Date.UTC(y, m - 1, d, h, mi);
  let ts = guess - offsetMs(guess);
  ts = guess - offsetMs(ts);
  return new Date(ts).toISOString();
}

/** UTC ISO string → Kyiv wall-clock parts for <input type=date|time>. */
export function isoToKyiv(iso: string): { date: string; time: string } {
  const p = kyivParts(Date.parse(iso));
  return { date: `${p.year}-${pad(p.month)}-${pad(p.day)}`, time: `${pad(p.hour)}:${pad(p.minute)}` };
}

export const formatDate = (iso: string) => dateFmt.format(new Date(iso));
export const formatTime = (iso: string) => timeFmt.format(new Date(iso));
export const formatDateTime = (iso: string) => `${formatDate(iso)} ${formatTime(iso)}`;
export const formatLongDate = (d: Date) => longDateFmt.format(d);

export function formatTimeLeft(ms: number): string {
  if (ms < 0) return t("time.overdue");
  const mins = Math.floor(ms / 60_000);
  if (mins < 1) return t("time.lessThanMinute");
  if (mins < 60) return `${mins} ${t("time.m")}`;
  const hours = Math.floor(mins / 60);
  if (hours < 24) return mins % 60 ? `${hours} ${t("time.h")} ${mins % 60} ${t("time.m")}` : `${hours} ${t("time.h")}`;
  const days = Math.floor(hours / 24);
  return hours % 24 ? `${days} ${t("time.d")} ${hours % 24} ${t("time.h")}` : `${days} ${t("time.d")}`;
}

export type Urgency = "overdue" | "soon" | "later";

export function urgency(iso: string, now: number): Urgency {
  const ms = Date.parse(iso) - now;
  return ms < 0 ? "overdue" : ms < 24 * HOUR ? "soon" : "later";
}

/** Label for a reminder offset, e.g. 1440 → "1 д", 180 → "3 год". */
export function formatOffset(min: number): string {
  if (min % 1440 === 0) return `${min / 1440} ${t("time.d")}`;
  if (min % 60 === 0) return `${min / 60} ${t("time.h")}`;
  return `${min} ${t("time.m")}`;
}

const weekdayFmt = new Intl.DateTimeFormat("uk-UA", { timeZone: TZ, weekday: "short" });

/** Weekday + day.month in Kyiv, e.g. "пт, 12.12". */
export function formatShortDay(iso: string): string {
  const [, m, d] = isoToKyiv(iso).date.split("-");
  return `${weekdayFmt.format(new Date(iso))}, ${d}.${m}`;
}

/** Short due label for list rows, e.g. "пт, 12.12 23:59". */
export function formatShortDue(iso: string): string {
  return `${formatShortDay(iso)} ${isoToKyiv(iso).time}`;
}

export interface DayCell {
  date: string; // YYYY-MM-DD (Kyiv)
  weekday: string; // "пн"
  day: number;
  isToday: boolean;
}

/** `count` consecutive Kyiv calendar days starting today. */
export function upcomingDays(now: number, count = 7): DayCell[] {
  const today = isoToKyiv(new Date(now).toISOString()).date;
  const cells: DayCell[] = [];
  // Step from Kyiv noon so DST shifts never skip or repeat a day.
  let ts = Date.parse(kyivToIso(today, "12:00"));
  for (let i = 0; i < count; i++) {
    const iso = new Date(ts).toISOString();
    const date = isoToKyiv(iso).date;
    cells.push({ date, weekday: weekdayFmt.format(new Date(ts)), day: Number(date.slice(8)), isToday: i === 0 });
    ts += 24 * HOUR;
  }
  return cells;
}

/** Kyiv calendar date ("YYYY-MM-DD") of an instant. */
export const kyivDate = (iso: string) => isoToKyiv(iso).date;
