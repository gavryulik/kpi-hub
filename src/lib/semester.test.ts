import { describe, expect, it } from "vitest";
import { canStartAfresh, freshDefault, initialArchive, rowDetails, startInput, termKey } from "./semester";
import type { SemesterProposal, SemesterRow, Term } from "./types";

const row = (id: number, works = 0, hasRso = false, yearly = false, combined = false): SemesterRow => ({ id, name: `П${id}`, works, hasRso, yearly, combined });
const term = (year: number, half: 1 | 2): Term => ({ id: null, year, half, label: `${half} семестр ${year}` });
const proposal: SemesterProposal = {
  auto: true,
  closing: term(2026, 1),
  options: [term(2025, 2), term(2026, 1), term(2026, 2)],
  gone: [row(1, 3, true), row(2)],
  continuing: [row(3, 0, true, true), row(5, 2, true), row(6, 0, false), row(7, 1, true, false, true)],
  other: [row(4)],
  sessionOngoing: false,
  lastExam: null,
};

describe("the new semester window", () => {
  it("ticks the subjects that are gone from the schedule", () => {
    expect(initialArchive(proposal)).toEqual([1, 2]);
  });

  it("says what goes along", () => {
    expect(rowDetails(row(1, 3, true))).toBe("3 роботи · з РСО");
    expect(rowDetails(row(2))).toBe("без робіт");
  });

  it("sends the chosen semester and only subjects of the window", () => {
    expect(startInput(proposal, termKey(proposal.closing), [2, 1, 4, 99, 1])).toEqual({ closing: { year: 2026, half: 1 }, archive: [1, 2, 4], fresh: [] });
    expect(startInput(proposal, "2025-2", [])).toEqual({ closing: { year: 2025, half: 2 }, archive: [], fresh: [] });
    expect(startInput(proposal, "nonsense", [3]).closing).toEqual({ year: 2026, half: 1 });
  });

  it("starts continuing subjects afresh, copying the rules only where there are some", () => {
    const [yearly, plain, bare, pair] = proposal.continuing;
    expect([yearly, plain, bare, pair].map(canStartAfresh)).toEqual([false, true, true, false]);
    expect(freshDefault(plain)).toEqual({ copyRso: true });
    expect(freshDefault(bare)).toEqual({ copyRso: false });
    const fresh = { 3: { copyRso: true }, 5: { copyRso: true }, 6: { copyRso: true }, 7: { copyRso: true }, 99: { copyRso: true } };
    expect(startInput(proposal, "2026-1", [], fresh).fresh).toEqual([{ subjectId: 5, copyRso: true }, { subjectId: 6, copyRso: false }]);
    expect(startInput(proposal, "2026-1", [], { 5: { copyRso: false } }).fresh).toEqual([{ subjectId: 5, copyRso: false }]);
  });
});
