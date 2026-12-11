import { describe, expect, it } from "vitest";
import { assignmentParts, deadlineParts, joinParts } from "./deadlines";
import { topicOf } from "./topic";
import type { Assignment, DeadlineItem } from "./types";

describe("topicOf", () => {
  it("drops a topic that only says the type and number again, however it is written", () => {
    for (const t of ["Практична 1", "Практична №1", "практична  №  1", "ПР 1", "ПР-1", "Пр. #1", "Практична робота № 1.", "Практичне заняття 1"]) {
      expect(topicOf("practical", 1, t), t).toBe("");
    }
    expect(topicOf("lab", 2, "Лаб. робота 2")).toBe("");
    expect(topicOf("test", 1, "Контрольна - 1")).toBe("");
    expect(topicOf("lab", null, "Лабораторні")).toBe("");
    expect(topicOf("bonus", 1, "Бонус 1")).toBe("");
    expect(topicOf("exam", 1, "Екзамен 1")).toBe("");
    expect(topicOf("bonus", 1, "КАХУТ - БОНУС")).toBe("КАХУТ - БОНУС"); // says more than the type
  });
  it("keeps what carries its own meaning", () => {
    expect(topicOf("test", 1, "МКР - 1")).toBe("МКР - 1");
    expect(topicOf("practical", 1, "Семінар 1")).toBe("Семінар 1");
    expect(topicOf("practical", 1, "Практична 3")).toBe("Практична 3"); // another number
    expect(topicOf("practical", 1, "Лаб 1")).toBe("Лаб 1"); // another type
    expect(topicOf("practical", 1, "Практична 1-3")).toBe("Практична 1-3");
    expect(topicOf("practical", 1, "Практична 1.2")).toBe("Практична 1.2");
    expect(topicOf("other", null, "Семінар 3")).toBe("Семінар 3");
  });
  it("cuts the repeated head off a longer topic", () => {
    expect(topicOf("practical", 3, "Практична 3. Тема про масиви")).toBe("Тема про масиви");
    expect(topicOf("lab", 1, "ЛР №1: Стек і черга")).toBe("Стек і черга");
    expect(topicOf("lab", 1, "Лаб 1 – Списки")).toBe("Списки");
    expect(topicOf("practical", 3, "Семінар 3. Тема")).toBe("Семінар 3. Тема");
  });
});

describe("rows never say the type and number twice", () => {
  const work = { kind: "practical", number: 1, title: "Практична 1" } as Assignment;
  it("in the works list, deadlines and dialogs", () => {
    expect(assignmentParts(work)).toEqual({ head: "Практична №1", topic: "" });
    expect(joinParts(assignmentParts(work))).toBe("Практична №1");
    expect(deadlineParts({ source: "assignment", ...work } as unknown as DeadlineItem).topic).toBe("");
  });
});
