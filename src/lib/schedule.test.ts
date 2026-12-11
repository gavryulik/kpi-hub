import { describe, expect, it } from "vitest";
import {
  STANDARD_SLOTS,
  emptySchedule,
  addDays, addMinutes, isOngoing, isValidUrl, lessonEnd, pairTimer, suggestShortName, suggestSubjectName,
  unboundDisciplines, upcomingDayHeading, pairsCountText, weekMonday,
} from "./schedule";
import type { Lesson, Occurrence } from "./types";

describe("time helpers", () => {
  it("pair end and minute math", () => {
    expect(lessonEnd("08:30")).toBe("10:05");
    expect(lessonEnd("16:10")).toBe("17:45");
    expect(addMinutes("23:30", 45)).toBe("00:15");
  });
  it("calendar days across month and year", () => {
    expect(addDays("2026-11-30", 7)).toBe("2026-12-07");
    expect(addDays("2026-12-28", 7)).toBe("2027-01-04");
    expect(addDays("2026-03-01", -1)).toBe("2026-02-28");
  });
  it("week to show", () => {
    expect(weekMonday("2026-11-30", 2, 2)).toBe("2026-11-30");
    expect(weekMonday("2026-11-30", 2, 1)).toBe("2026-12-07");
    expect(weekMonday("2026-11-30", null, 1)).toBe("2026-11-30");
  });
});

describe("subject suggestions", () => {
  it("short names", () => {
    expect(suggestShortName("Алгоритми та структури даних. Частина 1. Основи алгоритмізації")).toBe("АСД");
    expect(suggestShortName("Вища математика")).toBe("ВМ");
    expect(suggestShortName("Фізика")).toBe("Фізика");
    expect(suggestShortName("Програмування")).toBe("Прог");
    expect(suggestShortName("Веб-дизайн")).toBe("ВД");
  });
  it("subject name drops the part suffix", () => {
    expect(suggestSubjectName("Алгоритми та структури даних. Частина 1. Основи алгоритмізації")).toBe(
      "Алгоритми та структури даних",
    );
    expect(suggestSubjectName("Англійська мова")).toBe("Англійська мова");
  });
});

const lesson = (name: string, subjectId: number | null): Lesson => ({
  id: 1, source: "kpi", week: 1, day: 1, start: "08:30", name, kind: "lec", lecturer: null, location: null,
  dates: [], lessonKey: name, room: null, url: null, subjectId,
});

describe("misc", () => {
  it("unbound disciplines are unique and sorted", () => {
    expect(unboundDisciplines([lesson("Фізика", null), lesson("Англійська", null), lesson("Фізика", null), lesson("АСД", 3)]))
      .toEqual(["Англійська", "Фізика"]);
  });
  it("ongoing", () => {
    const o: Occurrence = { lesson: lesson("X", null), date: "2026-12-07", startsAt: "2026-12-07T06:30:00Z", endsAt: "2026-12-07T08:05:00Z" };
    expect(isOngoing(o, Date.parse("2026-12-07T07:00:00Z"))).toBe(true);
    expect(isOngoing(o, Date.parse("2026-12-07T08:05:00Z"))).toBe(false);
  });
  it("urls", () => {
    expect(isValidUrl("https://meet.google.com/abc")).toBe(true);
    expect(isValidUrl("meet.google.com")).toBe(false);
    expect(isValidUrl("javascript:alert(1)")).toBe(false);
  });
});

describe("pairTimer", () => {
  const occ = (date: string, startsAt: string, endsAt: string, start: string): Occurrence => ({
    lesson: { ...lesson("АСД", 1), start }, date, startsAt, endsAt,
  });
  // Monday 07.12.2026, 09:00 Kyiv = 07:00Z
  const now = Date.parse("2026-12-07T07:00:00Z");
  it("ongoing shows time left", () => {
    expect(pairTimer(occ("2026-12-07", "2026-12-07T06:30:00Z", "2026-12-07T08:05:00Z", "08:30"), true, now)).toBe("лишилось 1 год 5 хв");
  });
  it("later today", () => {
    expect(pairTimer(occ("2026-12-07", "2026-12-07T07:25:00Z", "2026-12-07T09:00:00Z", "09:25"), false, now)).toBe("через 25 хв");
  });
  it("tomorrow and later days", () => {
    expect(pairTimer(occ("2026-12-08", "2026-12-08T06:30:00Z", "2026-12-08T08:05:00Z", "08:30"), false, now)).toBe("завтра о 08:30");
    expect(pairTimer(occ("2026-12-10", "2026-12-10T06:30:00Z", "2026-12-10T08:05:00Z", "08:30"), false, now)).toBe("чт, 10.12 о 08:30");
  });
  it("late evening: Kyiv date decides 'tomorrow'", () => {
    const late = Date.parse("2026-12-07T21:30:00Z"); // 23:30 Kyiv, still Monday
    expect(pairTimer(occ("2026-12-08", "2026-12-08T06:30:00Z", "2026-12-08T08:05:00Z", "08:30"), false, late)).toBe("завтра о 08:30");
  });
});

describe("upcomingDayHeading", () => {
  it("tomorrow is just «Завтра»", () => {
    expect(upcomingDayHeading("2026-12-07", 1)).toBe("Завтра");
  });
  it("a later day gets the weekday (accusative) and the date", () => {
    expect(upcomingDayHeading("2026-12-07", 3)).toBe("У понеділок, 7 грудня");
    expect(upcomingDayHeading("2026-12-08", 2)).toBe("У вівторок, 8 грудня");
    expect(upcomingDayHeading("2026-12-09", 2)).toBe("У середу, 9 грудня");
    expect(upcomingDayHeading("2026-12-10", 2)).toBe("У четвер, 10 грудня");
    expect(upcomingDayHeading("2026-12-11", 2)).toBe("У п'ятницю, 11 грудня");
    expect(upcomingDayHeading("2026-12-12", 2)).toBe("У суботу, 12 грудня");
    expect(upcomingDayHeading("2026-12-13", 2)).toBe("У неділю, 13 грудня");
  });
  it("month and year boundaries", () => {
    expect(upcomingDayHeading("2026-12-31", 4)).toBe("У четвер, 31 грудня");
    expect(upcomingDayHeading("2027-01-01", 2)).toBe("У п'ятницю, 1 січня");
  });
});

describe("pairsCountText", () => {
  it("declines «пара»", () => {
    expect([1, 2, 4, 5, 11, 21].map(pairsCountText)).toEqual(["1 пара", "2 пари", "4 пари", "5 пар", "11 пар", "21 пара"]);
  });
});

describe("emptySchedule", () => {
  const meta = { groupId: 5, fetchedAt: "2026-12-09T08:00:00Z" };
  it("tells the cases of an empty schedule apart", () => {
    expect(emptySchedule({ meta: { groupId: null, fetchedAt: null }, kpiLessons: 0 }, null)).toBe("noGroup");
    expect(emptySchedule({ meta: { groupId: null, fetchedAt: null }, kpiLessons: 0 }, null, " ")).toBe("noGroup");
    // BUG-01: a typed group the KPI schedule does not know is not «no group»
    expect(emptySchedule({ meta: { groupId: null, fetchedAt: null }, kpiLessons: 0 }, null, "ЯЯ-99")).toBe("unknownGroup");
    expect(emptySchedule({ meta, kpiLessons: 0 }, 5)).toBe("notPublished");
    expect(emptySchedule({ meta: { groupId: null, fetchedAt: null }, kpiLessons: 0 }, 5)).toBe("notLoaded");
    // the cache is another group's: this one has not been downloaded yet
    expect(emptySchedule({ meta, kpiLessons: 0 }, 6)).toBe("notLoaded");
    expect(emptySchedule({ meta, kpiLessons: 12 }, 5)).toBe("allHidden");
  });
});

describe("STANDARD_SLOTS", () => {
  it("is the KPI grid", () => {
    expect(STANDARD_SLOTS).toEqual(["08:30", "10:25", "12:20", "14:15", "16:10", "18:05", "20:00"]);
  });
});
