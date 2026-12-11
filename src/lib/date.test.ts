import { describe, expect, it } from "vitest";
import {
  formatDate, formatDateTime, formatOffset, formatShortDue, formatTimeLeft, isoToKyiv, kyivToIso, upcomingDays, urgency,
} from "./date";

describe("Kyiv time conversion", () => {
  it("winter (UTC+2)", () => {
    expect(kyivToIso("2026-12-05", "12:00")).toBe("2026-12-05T10:00:00.000Z");
  });
  it("summer (UTC+3)", () => {
    expect(kyivToIso("2026-07-01", "12:00")).toBe("2026-07-01T09:00:00.000Z");
  });
  it("roundtrips, including around midnight", () => {
    for (const [d, t] of [["2026-12-05", "23:59"], ["2026-07-01", "00:30"], ["2026-03-29", "05:00"]]) {
      expect(isoToKyiv(kyivToIso(d, t))).toEqual({ date: d, time: t });
    }
  });
});

describe("formatting", () => {
  it("uses DD.MM.YYYY and 24h time in Kyiv", () => {
    expect(formatDate("2026-12-05T10:00:00Z")).toBe("05.12.2026");
    expect(formatDateTime("2026-12-05T10:00:00Z")).toBe("05.12.2026 12:00");
    expect(formatDateTime("2026-12-05T22:30:00Z")).toBe("06.12.2026 00:30");
  });
  it("time left", () => {
    expect(formatTimeLeft(-1)).toBe("прострочено");
    expect(formatTimeLeft(30_000)).toBe("менше хвилини");
    expect(formatTimeLeft(45 * 60_000)).toBe("45 хв");
    expect(formatTimeLeft(3 * 3_600_000 + 5 * 60_000)).toBe("3 год 5 хв");
    expect(formatTimeLeft(26 * 3_600_000)).toBe("1 д 2 год");
    expect(formatTimeLeft(2 * 86_400_000)).toBe("2 д");
  });
  it("offset labels", () => {
    expect(formatOffset(1440)).toBe("1 д");
    expect(formatOffset(180)).toBe("3 год");
    expect(formatOffset(30)).toBe("30 хв");
  });
});

describe("urgency", () => {
  const now = Date.parse("2026-12-05T10:00:00Z");
  it("classifies", () => {
    expect(urgency("2026-12-05T09:00:00Z", now)).toBe("overdue");
    expect(urgency("2026-12-06T09:00:00Z", now)).toBe("soon");
    expect(urgency("2026-12-07T10:00:00Z", now)).toBe("later");
  });
});

describe("week helpers", () => {
  it("short due label", () => {
    expect(formatShortDue("2026-12-11T21:59:00Z")).toBe("пт, 11.12 23:59");
  });
  it("7 days from today in Kyiv, across a DST change", () => {
    const days = upcomingDays(Date.parse("2026-03-27T22:30:00Z")); // 28.03 00:30 Kyiv, DST on 29.03
    expect(days.map((d) => d.date)).toEqual([
      "2026-03-28", "2026-03-29", "2026-03-30", "2026-03-31", "2026-04-01", "2026-04-02", "2026-04-03",
    ]);
    expect(days[0]).toMatchObject({ isToday: true, day: 28, weekday: "сб" });
  });
});
