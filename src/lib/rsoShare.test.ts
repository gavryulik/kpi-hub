import { describe, expect, it } from "vitest";
import {
  choicesOf, conflictOf, conflicts, initialPicks, initialRows, orderedPicks, pickAll, retarget, setAll, shareFileName, takenBy, toggle,
} from "./rsoShare";
import type { RsoCandidate, RsoEntry, RsoPackage, SubjectStats } from "./types";

const cand = (subjectId: number, state: RsoCandidate["state"] = "ready"): RsoCandidate => ({ subjectId, name: `П${subjectId}`, state });
const pack = { title: "x", controlType: "exam", admissionThreshold: null, scale: [], bonusCap: 0, creditWork: false, parts: [] } as unknown as RsoPackage;
const entry = (title: string, ok = true): RsoEntry => ({ title, package: ok ? pack : null, errors: ok ? [] : ["помилка"], warnings: [] });
const stat = (subjectId: number, rso: boolean, works = 0): SubjectStats =>
  ({ subjectId, works: { done: 0, total: works }, rso: rso ? ({} as SubjectStats["rso"]) : null, group: null });

describe("sharing several subjects", () => {
  it("names the file after the group and the count", () => {
    expect(shareFileName("ХХ-61", 5)).toBe("РСО ХХ-61 (5 предметів)");
    expect(shareFileName(" ХХ-61 ", 1)).toBe("РСО ХХ-61 (1 предмет)");
    expect(shareFileName("", 3)).toBe("РСО (3 предмети)");
  });

  it("offers only subjects whose rules can travel, the current one ticked", () => {
    const list = [cand(1), cand(2, "incomplete"), cand(3, "combined"), cand(4)];
    expect(initialPicks(list, 4)).toEqual([4]);
    expect(initialPicks(list, 2)).toEqual([]); // incomplete: cannot be ticked
    expect(initialPicks(list, 9)).toEqual([]); // no rules: not in the list at all
    expect(pickAll(list)).toEqual([1, 4]);
    expect(orderedPicks(list, [4, 2, 1, 3])).toEqual([1, 4]);
    expect(orderedPicks(list, [])).toEqual([]);
  });
});

describe("importing a set", () => {
  const stats = { 10: stat(10, false), 11: stat(11, true), 12: stat(12, false, 3) };

  it("ticks found subjects that have nothing to replace", () => {
    const rows = initialRows([entry("БД"), entry("СДА"), entry("Невідомий"), entry("Зламаний", false), entry("Роботи")], [10, 11, null, 10, 12], stats);
    expect(rows.map((r) => [r.targetId, r.include, r.valid])).toEqual([
      [10, true, true],
      [11, false, true], // already has rules: waits for a tick
      [null, false, true], // not found: choose by hand or skip
      [null, false, false], // broken: never applied
      [12, false, true], // has works
    ]);
    expect(choicesOf(rows)).toEqual([{ index: 0, subjectId: 10 }]);
  });

  it("names what would be replaced", () => {
    expect(conflictOf(stats[10])).toBeNull();
    expect(conflictOf(stats[11])).toBe("rso");
    expect(conflictOf(stats[12])).toBe("works");
    expect(conflictOf(undefined)).toBeNull();
    let rows = initialRows([entry("БД"), entry("СДА")], [10, 11], stats);
    expect(conflicts(rows, stats)).toEqual([]);
    rows = toggle(rows, 1, true);
    expect(conflicts(rows, stats).map((r) => r.targetId)).toEqual([11]);
  });

  it("lets a row go elsewhere or be skipped, one subject per row", () => {
    let rows = initialRows([entry("А"), entry("Б")], [10, null], stats);
    expect(takenBy(rows, 1)).toEqual([10]);
    rows = retarget(rows, 1, 12);
    expect(choicesOf(rows)).toEqual([{ index: 0, subjectId: 10 }, { index: 1, subjectId: 12 }]);
    rows = retarget(rows, 0, null);
    expect(choicesOf(rows)).toEqual([{ index: 1, subjectId: 12 }]);
    // a row without a subject cannot be ticked
    expect(choicesOf(toggle(rows, 0, true))).toEqual([{ index: 1, subjectId: 12 }]);
  });

  it("ticks all that can be applied and never the same subject twice", () => {
    const rows = initialRows([entry("А"), entry("Б"), entry("В", false), entry("Г")], [10, 11, null, null], stats);
    const twice = rows.map((r) => (r.index === 3 ? { ...r, targetId: 10 } : r));
    expect(choicesOf(setAll(twice, true))).toEqual([{ index: 0, subjectId: 10 }, { index: 1, subjectId: 11 }]);
    expect(choicesOf(setAll(twice, false))).toEqual([]);
  });
});
