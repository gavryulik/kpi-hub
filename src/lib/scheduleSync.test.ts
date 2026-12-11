import { describe, expect, it } from "vitest";
import { countPairs, ScheduleError } from "./kpiApi";
import { isStale } from "./scheduleSync";
import type { ScheduleView } from "./types";

const view = (groupId: number | null, fetchedAt: string | null): ScheduleView => ({
  meta: { groupId, groupName: "ТС-01", fetchedAt, week1Monday: null },
  lessons: [],
  kpiLessons: 0,
  currentWeek: null,
  currentMonday: "2026-11-30",
});

describe("isStale", () => {
  const now = Date.parse("2026-12-06T12:00:00Z");
  it("fresh cache for the same group", () => {
    expect(isStale(view(990001, "2026-12-06T08:00:00Z"), 990001, now)).toBe(false);
  });
  it("older than a day, never fetched, or another group", () => {
    expect(isStale(view(990001, "2026-12-05T11:00:00Z"), 990001, now)).toBe(true);
    expect(isStale(view(990001, null), 990001, now)).toBe(true);
    expect(isStale(view(5000, "2026-12-06T08:00:00Z"), 990001, now)).toBe(true);
  });
});

describe("countPairs", () => {
  it("counts both weeks", () => {
    expect(
      countPairs({
        scheduleFirstWeek: [{ pairs: [{}, {}] }, { pairs: [] }],
        scheduleSecondWeek: [{ pairs: [{}] }],
      }),
    ).toBe(3);
  });
  it("rejects unexpected shapes", () => {
    expect(() => countPairs({ error: "x" })).toThrow(ScheduleError);
  });
});
