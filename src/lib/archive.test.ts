import { describe, expect, it } from "vitest";
import { groupArchive } from "./archive";
import type { Subject, Term } from "./types";

const subject = (id: number, name: string, archivedTerm: number | null) => ({ id, name, archivedTerm }) as Subject;
const term = (id: number, year: number, half: 1 | 2): Term => ({ id, year, half, label: `${half} семестр ${year}` });

describe("groupArchive", () => {
  it("groups by term in the given order, names sorted, unknown terms last", () => {
    const groups = groupArchive(
      [subject(1, "Фізика", 10), subject(2, "Алгебра", 10), subject(3, "Хімія", 11), subject(4, "Загублений", 99)],
      [term(11, 2026, 2), term(10, 2026, 1), term(12, 2025, 2)],
    );
    expect(groups.map((g) => [g.term?.id ?? null, g.subjects.map((s) => s.name)])).toEqual([
      [11, ["Хімія"]],
      [10, ["Алгебра", "Фізика"]],
      [null, ["Загублений"]],
    ]);
  });

  it("is empty without archived subjects", () => {
    expect(groupArchive([], [term(1, 2026, 1)])).toEqual([]);
  });
});
