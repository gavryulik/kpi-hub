import { describe, expect, it } from "vitest";
import { DEFAULT_REMINDER, defaultUntil, LESSON_REMINDERS, reminderFromKey, reminderKey } from "./calendarExport";
import type { Exam } from "./types";

const exam = (startsAt: string | null, status: Exam["status"] = "active") => ({ startsAt, status }) as Exam;

describe("defaultUntil", () => {
  it("is the day before the session when its schedule is there", () => {
    const exams = [exam("2027-01-14T08:30:00+02:00"), exam("2027-01-09T10:25:00+02:00")];
    expect(defaultUntil("2026-12-09", exams)).toBe("2027-01-08");
  });
  it("counts the day in Kyiv: an 00:30 start belongs to its Kyiv date", () => {
    expect(defaultUntil("2026-12-09", [exam("2027-01-08T22:30:00Z")])).toBe("2027-01-08"); // 09.01 00:30 Kyiv
  });
  it("is 16 weeks ahead without a session, or with only cancelled, undated or past entries", () => {
    expect(defaultUntil("2026-12-09", [])).toBe("2027-03-31");
    expect(defaultUntil("2026-12-09", null)).toBe("2027-03-31");
    const none = [exam("2027-01-14T08:30:00+02:00", "cancelled"), exam(null), exam("2026-12-01T08:30:00+02:00")];
    expect(defaultUntil("2026-12-09", none)).toBe("2027-03-31");
  });
  it("never ends before today: an entry tomorrow gives today", () => {
    expect(defaultUntil("2026-12-09", [exam("2026-12-10T08:30:00+02:00")])).toBe("2026-12-09");
    // one today is already the session: the next entry after today counts
    expect(defaultUntil("2026-12-09", [exam("2026-12-09T08:30:00+02:00"), exam("2026-12-12T08:30:00+02:00")])).toBe("2026-12-11");
  });
});

describe("lesson reminders", () => {
  it("offers none, 5, 10, 15, 30 minutes and an hour, 10 by default", () => {
    expect([...LESSON_REMINDERS]).toEqual([null, 5, 10, 15, 30, 60]);
    expect(DEFAULT_REMINDER).toBe(10);
  });
  it("goes to a select value and back", () => {
    for (const r of LESSON_REMINDERS) expect(reminderFromKey(reminderKey(r))).toBe(r);
    expect(reminderKey(null)).toBe("none");
    expect(reminderFromKey("7")).toBe(DEFAULT_REMINDER);
  });
});
