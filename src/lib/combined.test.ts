import { describe, expect, it } from "vitest";
import { maximaProblem, orderParts, otherMax, suggestGroupName } from "./combined";

const s = (name: string, shortName: string | null = null) => ({ name, shortName });

describe("suggestGroupName", () => {
  it("joins numbered parts of one discipline", () => {
    expect(suggestGroupName(s("Засади. Модуль 1", "ІЗСР 1"), s("Засади. Модуль 2", "ІЗСР 2"))).toBe("ІЗСР (1+2)");
  });
  it("keeps both names when they differ", () => {
    expect(suggestGroupName(s("Фізика"), s("Хімія", "Хім"))).toBe("Фізика + Хім");
  });
});

describe("orderParts", () => {
  it("puts part 1 first whichever page the wizard was opened from", () => {
    const one = s("а", "ІЗСР 1"), two = s("б", "ІЗСР 2");
    expect(orderParts(two, one)).toEqual([one, two]);
    expect(orderParts(one, two)).toEqual([one, two]);
  });
});

describe("maxima of the parts", () => {
  it("offers the rest of the hundred", () => {
    expect(otherMax(70)).toBe(30);
    expect(otherMax(7.5)).toBe(92.5);
    expect(otherMax(null)).toBeNull();
    expect(otherMax(120)).toBeNull();
  });
  it("accepts only two positive numbers that make exactly 100", () => {
    expect(maximaProblem(70, 30)).toBeNull();
    expect(maximaProblem(70, 20)).toBe("sum");
    expect(maximaProblem(70, 40)).toBe("sum");
    expect(maximaProblem(100, 0)).toBe("empty");
    expect(maximaProblem(null, 30)).toBe("empty");
  });
});
