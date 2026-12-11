import { describe, expect, it } from "vitest";
import { ratingRows } from "./rating";
import type { SubjectStats } from "./types";

const subject = (id: number) => ({ id, name: `S${id}` });
const rso = (earned: number) => ({ earned }) as SubjectStats["rso"];
const stats = (id: number, group: SubjectStats["group"] = null, earned = id): SubjectStats =>
  ({ subjectId: id, works: { done: id, total: 10 }, rso: rso(earned), group });
const pair = { id: 7, name: "ІЗСР (1+2)", firstSubjectId: 3, parts: [70, 30], works: { done: 5, total: 20 } };

describe("ratingRows", () => {
  it("shows a combined pair as one row, where part 1 is in the list", () => {
    const subjects = [subject(1), subject(2), subject(3), subject(4)];
    const all = { 1: stats(1), 2: stats(2, pair, 55), 3: stats(3, pair, 55), 4: stats(4) };
    const rows = ratingRows(subjects, all);
    expect(rows.map((r) => r.title)).toEqual(["S1", "ІЗСР (1+2)", "S4"]);
    expect(rows[1]).toMatchObject({ subject: { id: 3 }, parts: "70 + 30", works: { done: 5, total: 20 } });
    // counted once
    expect(rows.reduce((s, r) => s + (r.rso?.earned ?? 0), 0)).toBe(1 + 55 + 4);
  });

  it("leaves ordinary subjects as they are, also before the numbers load", () => {
    expect(ratingRows([subject(1)], {})).toEqual([{ subject: subject(1), title: "S1", parts: null, rso: null, works: null }]);
    expect(ratingRows([subject(1)], { 1: stats(1) })[0].works).toEqual({ done: 1, total: 10 });
  });
});
