import { describe, expect, it } from "vitest";
import { goalScale, admissionLine, creditLine, isBonusOver, defaultThreshold, deleteRsoDialog, describeAffected, orphanDecision, emptySlotNumbers, kindsFor, usedNumbers, verdictText, verdictTone, isNumbered, semesterMax, sortedScale, standingText, sumMax, workKindFor, halfSums, withYearly, syllabusWarning } from "./grading";
import { GRADING_KINDS, KINDS } from "./types";
import type { RsoBrief, AffectedItem, GradingKind, GradingSlot } from "./types";

const filled = (n: number): GradingSlot => ({
  assignmentId: n, kind: "lab", number: n, title: "", status: "done", points: 1, closed: true, extra: false,
});
const empty = (): GradingSlot => ({
  assignmentId: null, kind: null, number: null, title: null, status: null, points: null, closed: false, extra: false,
});

describe("work kinds", () => {
  it("maps grading kinds to work kinds", () => {
    expect(workKindFor("lab")).toBe("lab");
    expect(workKindFor("rgr")).toBe("rgr");
    expect(workKindFor("exam")).toBe("exam"); // every element kind has a work kind of its own
    expect(workKindFor("other")).toBe("other");
    expect(isNumbered("exam")).toBe(true);
    expect(workKindFor("bonus")).toBe("bonus"); // a bonus item gets works of its own kind
    expect(isNumbered("bonus")).toBe(true);
    expect(isNumbered("other")).toBe(false);
    expect(isNumbered("test")).toBe(true);
  });
  it("every kind of element has a work kind that the works know", () => {
    for (const k of GRADING_KINDS) expect(KINDS, k).toContain(workKindFor(k));
    expect(new Set(GRADING_KINDS.map(workKindFor)).size).toBe(GRADING_KINDS.length); // no two share one
  });
});

describe("emptySlotNumbers", () => {
  it("takes the free numbers of the item's range", () => {
    const item = { firstNumber: 4, count: 3, slots: [filled(4), filled(6), empty()] };
    expect(emptySlotNumbers(item)).toEqual([5]);
  });
  it("fills from the start of the range when nothing exists", () => {
    expect(emptySlotNumbers({ firstNumber: 4, count: 3, slots: [empty(), empty(), empty()] })).toEqual([4, 5, 6]);
  });
  it("continues after the highest number when the range is taken", () => {
    const item = { firstNumber: 1, count: 2, slots: [filled(1), filled(2), filled(7), empty()] };
    expect(emptySlotNumbers(item)).toEqual([8]);
  });
});

describe("numbering per kind", () => {
  const works = [
    ...[1, 2, 3, 4, 5, 6].map((n) => ({ kind: "lab", number: n })),
    { kind: "test", number: 1 },
    { kind: "other", number: null },
  ];
  it("collects the numbers of one kind only", () => {
    expect(usedNumbers(works, "lab")).toEqual([1, 2, 3, 4, 5, 6]);
    expect(usedNumbers(works, "test")).toEqual([1]);
    expect(usedNumbers(works, "rgr")).toEqual([]);
    expect(usedNumbers(works, "other")).toEqual([]);
  });
  it("a test after six labs is №1, the next one №2, labs go on from 7", () => {
    const tests = { firstNumber: 1, count: 3, slots: [empty(), empty(), empty()] };
    expect(emptySlotNumbers(tests, usedNumbers(works, "test"))).toEqual([2, 3, 4]); // №1 is taken by a test
    expect(emptySlotNumbers({ ...tests, slots: [empty()] }, [])).toEqual([1]);
    const labs = { firstNumber: 1, count: 6, slots: [empty()] };
    expect(emptySlotNumbers(labs, usedNumbers(works, "lab"))).toEqual([7]);
  });
  it("a gap in the kind's numbers is filled with the first free number", () => {
    const labs = { firstNumber: 1, count: 6, slots: [empty()] };
    expect(emptySlotNumbers(labs, [1, 2, 4, 5, 6])).toEqual([3]);
  });
  it("numbers of other items of the same kind are not handed out twice", () => {
    // item «4–6» when №5 belongs to the same kind but another (explicitly linked) item
    const second = { firstNumber: 4, count: 3, slots: [filled(4), empty(), empty()] };
    expect(emptySlotNumbers(second, [1, 2, 3, 4, 5])).toEqual([6, 7]);
  });
});

describe("sums and scale", () => {
  const items = [
    { kind: "lab" as const, count: 3, maxPoints: 3 },
    { kind: "lab" as const, count: 3, maxPoints: 8 },
    { kind: "exam" as const, count: 1, maxPoints: 60 },
    { kind: "bonus" as const, count: 1, maxPoints: 10 },
  ];
  it("a bonus without a mode is inside the 100: it is in both sums", () => {
    expect(sumMax(items)).toBe(103);
    expect(semesterMax(items)).toBe(43);
  });
  it("a bonus on top of the 100 is in neither sum", () => {
    const over = items.map((i) => (i.kind === "bonus" ? { ...i, bonusMode: "over" as const } : i));
    expect(sumMax(over)).toBe(93);
    expect(semesterMax(over)).toBe(33);
    expect(isBonusOver(over[3])).toBe(true);
    expect(isBonusOver({ kind: "lab", bonusMode: "over" })).toBe(false); // a mode means nothing for a lab
  });
  it("КДМ: six tests of 10, a РГР 25 and an inside bonus 15 make exactly 100, so no warning", () => {
    const kdm = [
      { kind: "test" as const, count: 6, maxPoints: 10, bonusMode: "inside" as const },
      { kind: "rgr" as const, count: 1, maxPoints: 25, bonusMode: "inside" as const },
      { kind: "bonus" as const, count: 1, maxPoints: 15, bonusMode: "inside" as const },
    ];
    expect(sumMax(kdm)).toBe(100);
    expect(sumMax(kdm.map((i) => (i.kind === "bonus" ? { ...i, bonusMode: "over" as const } : i)))).toBe(85);
  });
  it("sorts the scale from the top", () => {
    expect(sortedScale([{ min: 60 }, { min: 95 }, { min: 0 }]).map((b) => b.min)).toEqual([95, 60, 0]);
  });
});

describe("verdictText", () => {
  it("credit: «Зараховано · B», else the points still needed — never admission", () => {
    expect(verdictText("credited", "credit", "B", 0)).toBe("Зараховано · B");
    expect(verdictText("credited", "credit", null, 0)).toBe("Зараховано");
    expect(verdictText("not_credited", "credit", "FX", 12)).toBe("Потрібно ще 12 балів");
    expect(verdictText("not_credited", "credit", "FX", 0)).toBe("Ще не зараховано");
  });
  it("exam: admitted to the exam, points to go, out of reach", () => {
    expect(verdictText("admitted_to_exam", "exam", "FX", 0)).toBe("Допущено до екзамену");
    expect(verdictText("not_admitted", "exam", "FX", 0)).toBe("допуск недосяжний");
  });
  it("«до допуску N балів» reads naturally in Ukrainian", () => {
    expect(verdictText("possible", "exam", null, 1)).toBe("до допуску 1 бал");
    expect(verdictText("possible", "exam", null, 3)).toBe("до допуску 3 бали");
    expect(verdictText("possible", "exam", null, 12)).toBe("до допуску 12 балів");
    expect(verdictText("possible", "exam", null, 7.5)).toBe("до допуску 7,5 бала");
  });
  it("tones", () => {
    expect([verdictTone("credited"), verdictTone("admitted_to_exam")]).toEqual(["good", "good"]);
    expect([verdictTone("possible"), verdictTone("not_credited"), verdictTone("not_admitted")]).toEqual(["warn", "warn", "bad"]);
  });
});

describe("goalScale", () => {
  it("earned, reachable and the goal on one 0-100 scale", () => {
    const s = goalScale(28.5, 98.5, 60);
    expect([s.earnedPct, s.maxPct, s.goalPct]).toEqual([28.5, 98.5, 60]);
    expect([s.needed, s.achieved, s.reachable]).toEqual([31.5, false, true]);
  });
  it("a goal to the right of the maximum cannot be reached", () => {
    const s = goalScale(20, 55, 60);
    expect([s.reachable, s.achieved, s.needed]).toEqual([false, false, 40]);
  });
  it("a reached goal needs nothing more; the goal exactly at the maximum is still reachable", () => {
    expect(goalScale(64, 100, 60)).toMatchObject({ achieved: true, needed: 0, reachable: true });
    expect(goalScale(10, 60, 60).reachable).toBe(true);
  });
  it("the scale never goes past 100 and never below 0, however big the numbers", () => {
    const s = goalScale(100, 115, 100);
    expect([s.earnedPct, s.maxPct, s.goalPct]).toEqual([100, 100, 100]);
    expect(s.max).toBe(115); // the label keeps the real number
    expect(goalScale(0, 0, 60).earnedPct).toBe(0);
    expect(goalScale(-3, 50, 60).earnedPct).toBe(0);
  });
  it("the maximum is never below what is already earned", () => {
    expect(goalScale(70, 65, 60).max).toBe(70);
  });
});

describe("the one line of the top cards", () => {
  it("credit: points to go, credited, or out of reach; no paragraph", () => {
    expect(creditLine({ needed: 60, achieved: false, reachable: true })).toBe("До заліку: 60 балів");
    expect(creditLine({ needed: 1, achieved: false, reachable: true })).toBe("До заліку: 1 бал");
    expect(creditLine({ needed: 0, achieved: true, reachable: true })).toBe("Зараховано");
    expect(creditLine({ needed: 5, achieved: false, reachable: false })).toBe("Залік недосяжний");
  });
  it("exam: points to admission, admitted, or out of reach", () => {
    expect(admissionLine("possible", 24)).toBe("До допуску: 24 бали");
    expect(admissionLine("possible", 36)).toBe("До допуску: 36 балів");
    expect(admissionLine("admitted_to_exam", 0)).toBe("Допущено");
    expect(admissionLine("not_admitted", 0)).toBe("Допуск недосяжний");
    expect(admissionLine("no_admission", 0)).toBe("Допуск не передбачено");
  });
  it("the lines hold no long dash", () => {
    for (const line of [creditLine({ needed: 3, achieved: false, reachable: true }), admissionLine("possible", 3)]) {
      expect(line).not.toMatch(/[\u2013\u2014]/);
    }
  });
});

describe("the chip of «Рейтинг» and subject cards", () => {
  const rso = (p: Partial<RsoBrief>) =>
    ({ controlType: "credit", verdict: "not_credited", grade: "FX", toCredit: 12, maxPossible: 90, toGo: 0, ...p }) as RsoBrief;
  it("a credit says how much is missing, or that it is not credited when the works can not give it", () => {
    expect(standingText(rso({}))).toBe("Потрібно ще 12 балів");
    expect(standingText(rso({ maxPossible: 55 }))).toBe("Ще не зараховано");
    expect(standingText(rso({ verdict: "credited", grade: "C", toCredit: 0 }))).toBe("Зараховано · C");
  });
  it("an exam says what it said", () => {
    expect(standingText(rso({ controlType: "exam", verdict: "possible", toGo: 6 }))).toBe("до допуску 6 балів");
  });
});

describe("form of control", () => {
  const items = [
    { kind: "lab" as const, count: 8, maxPoints: 5 },
    { kind: "test" as const, count: 1, maxPoints: 20 },
    { kind: "exam" as const, count: 1, maxPoints: 40 },
  ];
  it("a credit has no exam kind to choose", () => {
    expect(kindsFor("exam")).toContain("exam");
    expect(kindsFor("credit")).not.toContain("exam");
    expect(kindsFor("credit")).toContain("bonus");
  });
  it("the admission threshold counts an inside bonus as semester points and ignores one on top", () => {
    const bonus = { kind: "bonus" as const, count: 1, maxPoints: 10 };
    expect(defaultThreshold([...items, { ...bonus, bonusMode: "over" }])).toBe(36);
    expect(defaultThreshold([...items, { ...bonus, bonusMode: "inside" }])).toBe(42);
  });
  it("the default admission threshold of an exam is 60% of the semester points", () => {
    expect(defaultThreshold(items)).toBe(36); // 60% of 60
  });
});

const removed: AffectedItem = {
  itemId: "m2", itemName: "МКР - 2", change: "removed", newCount: null,
  works: [{ id: 1, kind: "test", number: 2, title: "", points: 7.5 }],
};
const labs = (n: number) => Array.from({ length: n }, (_, i) => ({ id: i + 10, kind: "lab", number: i + 1, title: "", points: null }));

describe("describeAffected", () => {
  it("counts the works and offers to delete or keep them", () => {
    const d = describeAffected([removed]);
    expect(d.title).toBe("Елемент «МКР - 2» видаляється. Що зробити з його роботами?");
    expect(d.description).toContain("Контрольна №2 (7,5)");
    expect(d.description).toContain("Пов'язаних робіт: 1, з них з балами: 1.");
    expect(d.description).toContain("це не можна скасувати");
    expect([d.confirmLabel, d.secondaryLabel]).toEqual(["Видалити роботи", "Залишити роботи"]);
  });
  it("counts only graded works as graded", () => {
    const some = { ...removed, works: [...labs(3), { id: 99, kind: "lab", number: 4, title: "", points: 0 }] };
    expect(describeAffected([some]).description).toContain("Пов'язаних робіт: 4, з них з балами: 1.");
  });
  it("a lowered count talks about the extra works; several items are listed", () => {
    const reduced: AffectedItem = { ...removed, itemName: "Лаби", change: "reduced", newCount: 2 };
    expect(describeAffected([reduced]).title).toBe("У елементі «Лаби» зменшено кількість. Що зробити із зайвими роботами?");
    const d = describeAffected([removed, reduced]);
    expect(d.title).toBe("Що зробити з роботами змінених елементів?");
    expect(d.description).toContain("«МКР - 2» (видалено)");
    expect(d.description).toContain("«Лаби» (залишилось слотів: 2)");
  });
  it("custom-named works show their title; long lists are cut", () => {
    const custom = { ...removed, works: [{ id: 1, kind: "other", number: null, title: "Екзамен", points: null }] };
    expect(describeAffected([custom]).description).toContain("Екзамен");
    expect(describeAffected([{ ...removed, works: labs(12) }]).description).toContain("…і ще 4");
    // BUG-07: 8 elements of one work each: 4 headings and 4 works are listed, 4 works are left
    const eight = Array.from({ length: 8 }, (_, i) => ({ ...removed, itemId: `m${i}`, itemName: `МКР ${i + 1}`, works: labs(1) }));
    const d = describeAffected(eight).description;
    expect(d).toContain("…і ще 4");
    expect(d).toContain("\u00a0\u00a0\u00a0Лабораторна №1"); // the indent survives whitespace-pre-line
  });
});

describe("deleteRsoDialog", () => {
  it("stays short, with a single button, when no works are linked", () => {
    const d = deleteRsoDialog("КДМ", []);
    expect(d.title).toBe("Видалити РСО предмета «КДМ»?");
    expect(d.description).toBe("Зникнуть правила оцінювання. Цю дію не можна скасувати.");
    expect(d.secondaryLabel).toBeUndefined();
  });
  it("offers both ways when there are works", () => {
    const d = deleteRsoDialog("КДМ", [removed]);
    expect([d.confirmLabel, d.secondaryLabel]).toEqual(["Видалити РСО і роботи", "Видалити лише РСО"]);
    expect(d.description).toContain("Пов'язаних робіт: 1, з них з балами: 1.");
    expect(d.description).toContain("це не можна скасувати");
  });
});

describe("orphanDecision", () => {
  it("maps the dialog buttons to what the works get", () => {
    expect([orphanDecision("confirm"), orphanDecision("secondary"), orphanDecision("cancel")]).toEqual(["delete", "keep", null]);
  });
});

describe("yearly subject", () => {
  const it2 = (kind: GradingKind, count: number, maxPoints: number, semester: 1 | 2 | null = null) =>
    ({ id: kind, name: kind, kind, count, maxPoints, bonusMode: "inside" as const, semester });

  it("adds up each semester", () => {
    expect(halfSums([it2("practical", 5, 6, 1), it2("test", 1, 20, 1), it2("practical", 5, 6, 2), it2("exam", 1, 40, 2)])).toEqual([50, 70]);
    expect(halfSums([it2("lab", 2, 10)])).toEqual([0, 0]);
  });

  it("gives every element a semester when turned on, and drops them when off", () => {
    const g = { yearly: false, items: [it2("lab", 3, 10), it2("exam", 1, 40), it2("test", 1, 10, 2)] };
    const on = withYearly(g, true);
    expect(on.yearly).toBe(true);
    expect(on.items.map((i) => i.semester)).toEqual([1, 2, 2]);
    expect(withYearly(on, false).items.map((i) => i.semester)).toEqual([null, null, null]);
  });
});

describe("syllabusWarning", () => {
  it("warns that a yearly РСО turns into an ordinary one, asks to replace other rules, nothing without rules", () => {
    expect(syllabusWarning(true, true)?.description).toBe("Силабус замінить річну РСО звичайною (без розбивки на семестри). Продовжити?");
    expect(syllabusWarning(true, true)?.confirmLabel).toBe("Продовжити");
    expect(syllabusWarning(true, false)?.title).toBe("Замінити поточне РСО?");
    expect(syllabusWarning(false, false)).toBeNull();
  });
});
