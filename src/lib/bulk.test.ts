import { describe, expect, it } from "vitest";
import { kindFromPrefix, parseRange, planBulk } from "./bulk";

const ok = (text: string) => {
  const r = parseRange(text);
  if (r.status !== "ok") throw new Error(`${text}: ${r.status}`);
  return r;
};

describe("parseRange", () => {
  it.each(["ПР 1-5", "ПР 1–5", "ПР1-5", "  ПР 1 — 5  ", "ПР 1 - 5"])("reads %j", (text) => {
    expect(ok(text)).toMatchObject({ prefix: "ПР", numbers: [1, 2, 3, 4, 5] });
  });

  it("keeps multi-word prefixes and ranges that start later", () => {
    expect(ok("Лаб. робота 11-13")).toMatchObject({ prefix: "Лаб. робота", numbers: [11, 12, 13] });
  });

  it.each(["", "ПР", "ПР 1", "1-5", "ПР 1-5 повтор", "ПР 0-3", "Тема: графи"])("has no template in %j", (text) => {
    expect(parseRange(text).status).toBe("none");
  });

  it("rejects a reversed range and more than 30 elements", () => {
    expect(parseRange("ПР 5-1").status).toBe("reversed");
    expect(parseRange("ПР 1-31").status).toBe("tooMany");
    expect(ok("ПР 1-30").numbers).toHaveLength(30);
  });
});

describe("kindFromPrefix", () => {
  it("knows the usual abbreviations", () => {
    expect(kindFromPrefix("ПР")).toBe("practical");
    expect(kindFromPrefix("Практична №")).toBe("practical");
    expect(kindFromPrefix("Лаб.")).toBe("lab");
    expect(kindFromPrefix("МКР")).toBe("test");
    expect(kindFromPrefix("Тема")).toBeNull();
  });
});

describe("planBulk", () => {
  const base = { prefix: "ПР", numbers: [1, 2, 3], kind: "practical", works: [], itemNames: [] } as const;

  it("numbers the works and leaves the title to the type", () => {
    const p = planBulk({ ...base, mode: "works" });
    expect(p.entries).toEqual([
      { name: "ПР 1", number: 1, title: "" },
      { name: "ПР 2", number: 2, title: "" },
      { name: "ПР 3", number: 3, title: "" },
    ]);
    expect(p.skipped).toEqual([]);
  });

  it("skips what the subject already has, by number, title or РСО item name", () => {
    const p = planBulk({
      ...base, mode: "works",
      works: [{ kind: "practical", number: 1, title: "" }, { kind: "lab", number: 3, title: "пр2" }],
      itemNames: [],
    });
    expect(p.skipped).toEqual(["ПР 1", "ПР 2"]);
    expect(p.entries.map((e) => e.name)).toEqual(["ПР 3"]);
    expect(planBulk({ ...base, mode: "items", itemNames: ["пр 3"] }).skipped).toEqual(["ПР 3"]);
  });

  it("keeps an own prefix out of the topic and moves to a free number", () => {
    const p = planBulk({ ...base, prefix: "Захист", mode: "works", works: [{ kind: "practical", number: 1, title: "" }] });
    expect(p.skipped).toEqual([]);
    expect(p.entries).toEqual([
      { name: "Захист 1", number: 4, title: "" },
      { name: "Захист 2", number: 2, title: "" },
      { name: "Захист 3", number: 3, title: "" },
    ]);
  });

  it("a template never becomes a topic, whatever kind the work is", () => {
    for (const kind of ["lab", "practical", "coursework", "rgr", "test", "exam", "bonus"]) {
      const titles = planBulk({ ...base, kind, mode: "works", prefix: kind === "test" ? "МКР" : "Завдання" }).entries.map((e) => e.title);
      expect(titles.every((t) => t === ""), kind).toBe(true);
    }
  });

  it("does not number «Інше» works", () => {
    expect(planBulk({ ...base, kind: "other", mode: "works" }).entries[0]).toEqual({ name: "ПР 1", number: null, title: "ПР 1" });
  });
});
