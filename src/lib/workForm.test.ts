import { describe, expect, it } from "vitest";
import { AUTO, DETACHED, defaultItem, editKindOrNumber, nameNumber, pointsError, selectItem, slotNumbers, type WorkDraft } from "./workForm";
import type { GradingItemSummary, GradingKind } from "./types";

/** An item with `filled` of its `count` slots taken. */
function item(id: string, name: string, kind: GradingKind, firstNumber = 1, count = 1, filled = 0): GradingItemSummary {
  const slots = Array.from({ length: count }, (_, i) => ({
    assignmentId: i < filled ? 100 + i : null, kind: null, number: null, title: null, status: null, points: null, closed: false, extra: false,
  }));
  return { id, name, kind, bonusMode: "inside", firstNumber, count, maxPoints: 8, totalMax: 8 * count, earned: 0, graded: 0, remainingMax: 0, slots, semester: null };
}

const draft: WorkDraft = { rsoItem: AUTO, kind: "lab", number: "1", title: "", autoTitle: "" };
const seminars = [1, 2, 3].map((n) => item(`s${n}`, `Семінар ${n}`, "practical", n));
const tests = [item("m1", "МКР 1.1", "test", 1), item("m2", "МКР 1.2", "test", 2)];

describe("nameNumber", () => {
  it("takes the last number of the name, but not of a range", () => {
    expect(nameNumber("Семінар 3")).toBe(3);
    expect(nameNumber("МКР 1.2")).toBe(2);
    expect(nameNumber("Лабораторні 1–3")).toBeNull();
    expect(nameNumber("Практичні")).toBeNull();
  });
});

describe("slotNumbers", () => {
  // the same examples as the BUG-11 tests of `plan` in src-tauri/src/grading/autocreate.rs
  it("skips numbers of unlinked works and keeps counting after them", () => {
    expect(slotNumbers(item("new", "Практичні", "practical", 1, 5), [], [1, 2, 3, 4, 5])).toEqual([6, 7, 8, 9, 10]);
    expect(slotNumbers(item("kr", "МКР", "test", 1, 2), [], [1])).toEqual([2, 3]);
    const seminars = [item("s1", "Семінар 1", "practical", 1, 1, 1), item("s2", "Семінар 2", "practical", 2)];
    expect(slotNumbers(seminars[1], seminars, [1, 2])).toEqual([3]);
  });
  it("follows the name, else the item's range", () => {
    expect(slotNumbers(item("x", "Семінар 3", "practical", 1), [], [])).toEqual([3]);
    expect(slotNumbers(item("l", "Лабораторні 4–6", "lab", 4, 3), [], [4])).toEqual([5, 6, 7]);
  });
  it("falls back to the range when the named number is taken or shared", () => {
    expect(slotNumbers(tests[0], tests, [1])).toEqual([2]);
    const two = [item("a", "МКР 1.1", "test", 1), item("b", "МКР 2.1", "test", 2)];
    expect(slotNumbers(two[1], two, [])).toEqual([2]);
  });
});

describe("selectItem", () => {
  it("takes type and number from the element and leaves the topic empty", () => {
    expect(selectItem(draft, "s3", seminars, [])).toMatchObject({ rsoItem: "s3", kind: "practical", number: "3", title: "" });
    expect(selectItem(draft, "m2", tests, [])).toMatchObject({ kind: "test", number: "2", title: "" });
  });
  it("replaces them on another element, but keeps a topic the user wrote", () => {
    const first = selectItem(draft, "s1", seminars, []);
    expect(selectItem(first, "s2", seminars, [])).toMatchObject({ number: "2", title: "" });
    expect(selectItem({ ...first, title: "Реформація" }, "s2", seminars, []).title).toBe("Реформація");
  });
  it("gives an «Інше» element no number, and numbers several works of one element in the topic", () => {
    const other = [item("o", "Семінар", "other", 1, 3, 1)];
    expect(selectItem(draft, "o", other, [])).toMatchObject({ kind: "other", number: "", title: "Семінар 2" });
  });
  it("without a link keeps type and number and drops the suggested topic", () => {
    const bound = selectItem(draft, "s2", seminars, []);
    expect(selectItem(bound, DETACHED, seminars, [])).toMatchObject({ rsoItem: DETACHED, kind: "practical", number: "2", title: "" });
  });
});

describe("editing type or number by hand", () => {
  it("hands the link over to «за типом і номером» for a new work", () => {
    const bound = selectItem(draft, "s2", seminars, []);
    expect(editKindOrNumber(bound, { number: "5" }, true)).toMatchObject({ rsoItem: AUTO, number: "5", title: "" });
    expect(editKindOrNumber({ ...bound, rsoItem: DETACHED }, { kind: "lab" }, true).rsoItem).toBe(DETACHED);
    expect(editKindOrNumber(bound, { number: "5" }, false).rsoItem).toBe("s2");
  });
});

describe("defaultItem", () => {
  it("is the first element without a work, bonuses and exams aside", () => {
    const items = [item("a", "A", "lab", 1, 1, 1), item("b", "Бонус", "bonus"), item("e", "Екзамен", "exam"), item("c", "C", "lab", 2)];
    expect(defaultItem(items)?.id).toBe("c");
    expect(defaultItem([item("a", "A", "lab", 1, 1, 1)])).toBeUndefined();
  });
});

describe("pointsError", () => {
  it("rejects more than the element's maximum and negative points", () => {
    expect(pointsError("8", 8)).toBeNull();
    expect(pointsError("8.5", 8)).toBe("over");
    expect(pointsError("-1", 8)).toBe("negative");
    expect(pointsError("", 8)).toBeNull();
    expect(pointsError("50", null)).toBeNull();
  });
});

describe("the topic never repeats the type and number", () => {
  it("is left empty for every kind of element, the name of the element is not a topic", () => {
    const items = [item("p", "Практична 2", "practical", 2)];
    expect(selectItem(draft, "p", items, [])).toMatchObject({ number: "2", title: "", autoTitle: "" });
    expect(selectItem(draft, "m1", tests, [])).toMatchObject({ title: "", autoTitle: "" });
    for (const kind of ["lab", "coursework", "rgr", "test", "exam", "bonus"] as const) {
      expect(selectItem(draft, "x", [item("x", "Назва елемента", kind, 1)], []).title, kind).toBe("");
    }
  });
});
