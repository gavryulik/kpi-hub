import { describe, expect, it } from "vitest";
import { electiveAnswer, slotsText } from "./electives";
import type { Elective } from "./types";

const slot = (week: 1 | 2, day: number, start: string) => ({ week, day, start });
const item = (name: string, checked = false): Elective => ({ name, checked, slots: [slot(1, 1, "12:20")] });

describe("slotsText", () => {
  it("names the day and the number of the pair", () => {
    expect(slotsText([slot(1, 1, "12:20"), slot(2, 1, "12:20")])).toBe("Пн, 3 пара");
    expect(slotsText([slot(1, 4, "10:25"), slot(2, 4, "10:25"), slot(1, 2, "20:00"), slot(2, 2, "20:00")]))
      .toBe("Вт, 7 пара · Чт, 2 пара");
  });

  it("says which week when the overlap happens in one of them only", () => {
    expect(slotsText([slot(2, 6, "08:30")])).toBe("Сб, 1 пара (тиждень 2)");
  });

  it("shows the time of a class off the grid", () => {
    expect(slotsText([slot(1, 3, "19:00"), slot(2, 3, "19:00")])).toBe("Ср, 19:00");
  });
});

describe("electiveAnswer", () => {
  it("splits the list into the marked and the rest", () => {
    const list = [item("Німецька"), item("Французька"), item("Іспанська")];
    expect(electiveAnswer(list, new Set(["Французька"]))).toEqual({
      shown: ["Французька"],
      hidden: ["Німецька", "Іспанська"],
    });
  });
});
