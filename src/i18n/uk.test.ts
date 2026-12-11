import { describe, expect, it } from "vitest";
import { formatCount, formatNumber, plural, t } from "./uk";

describe("t()", () => {
  it("returns plain strings", () => {
    expect(t("common.delete")).toBe("Видалити");
  });
  it("fills placeholders and leaves unknown ones intact", () => {
    expect(t("confirm.deleteSubject", { name: "АСД" })).toBe("Видалити предмет «АСД»?");
    expect(t("confirm.deleteSubject", {})).toBe("Видалити предмет «{name}»?");
  });
});

describe("negative zero", () => {
  it("is shown as 0, never as «-0»", () => {
    expect(formatNumber(-0)).toBe("0");
    expect(formatNumber(0)).toBe("0");
    expect(formatCount(-0, "points")).toBe("0 балів");
    expect(formatNumber(-0.5)).toBe("-0,5");
    expect(formatNumber(7.5)).toBe("7,5");
  });
});

describe("plural()", () => {
  const forms = { one: "бал", few: "бали", many: "балів", other: "бала" };
  it.each([
    [1, "бал"], [21, "бал"], [101, "бал"],
    [2, "бали"], [4, "бали"], [22, "бали"],
    [0, "балів"], [5, "балів"], [11, "балів"], [12, "балів"], [14, "балів"], [25, "балів"], [111, "балів"],
    [7.5, "бала"], [0.5, "бала"],
  ])("%s → %s", (n, word) => {
    expect(plural(n, forms)).toBe(word);
  });
});

describe("formatCount()", () => {
  it("formats number and word", () => {
    expect(formatCount(1, "points")).toBe("1 бал");
    expect(formatCount(3, "points")).toBe("3 бали");
    expect(formatCount(7, "points")).toBe("7 балів");
    expect(formatCount(7.5, "points")).toBe("7,5 бала");
    expect(formatCount(1, "newSubjects")).toBe("1 новий предмет");
    expect(formatCount(3, "newSubjects")).toBe("3 нові предмети");
    expect(formatCount(9, "newSubjects")).toBe("9 нових предметів");
    expect(t("schedule.import.added", { count: formatCount(9, "newSubjects") })).toBe("Додано 9 нових предметів з розкладу");
  });
});

describe("accusative after «Створити / Створено» (BUG-24)", () => {
  it.each([
    [1, "1 роботу"], [2, "2 роботи"], [4, "4 роботи"], [5, "5 робіт"],
    [11, "11 робіт"], [12, "12 робіт"], [14, "14 робіт"], [21, "21 роботу"], [22, "22 роботи"], [111, "111 робіт"],
  ])("%s → %s", (n, text) => {
    expect(formatCount(n, "worksAcc")).toBe(text);
    expect(t("grading.createMissingTitle", { count: formatCount(n, "worksAcc") })).toBe(`Створити ${text}?`);
  });
});

describe("counted words that used to be hardcoded", () => {
  it.each([[1, "1 символ"], [3, "3 символи"], [11, "11 символів"], [21, "21 символ"], [22, "22 символи"]])("%s → %s", (n, text) => {
    expect(formatCount(n, "characters")).toBe(text);
  });
  it.each([[1, "1 бала"], [2, "2 балів"], [11, "11 балів"], [21, "21 бала"], [100, "100 балів"], [7.5, "7,5 бала"]])("genitive: з %s → %s", (n, text) => {
    expect(formatCount(n, "pointsGen")).toBe(text);
  });
});
