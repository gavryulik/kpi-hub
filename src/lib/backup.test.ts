import { describe, expect, it } from "vitest";
import { backupStale, restoreWarning } from "./backup";

const now = Date.parse("2026-12-31T12:00:00Z");

describe("backup reminder", () => {
  it("after more than 30 days, or when there never was a copy", () => {
    expect(backupStale(null, now)).toBe(true);
    expect(backupStale("2026-12-01T12:00:00Z", now)).toBe(false); // exactly 30 days
    expect(backupStale("2026-12-01T11:00:00Z", now)).toBe(true);
    expect(backupStale("2026-12-30T12:00:00Z", now)).toBe(false);
  });
});

describe("restore confirmation", () => {
  it("says what the copy holds", () => {
    const text = restoreWarning({ createdAt: "2026-12-09T10:00:00Z", subjects: 3, files: 2, bytes: 1 });
    expect(text).toContain("09.12.2026");
    expect(text).toContain("3 предмети");
    expect(text).toContain("2 файли");
  });
});
