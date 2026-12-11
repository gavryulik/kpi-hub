import { describe, expect, it, vi } from "vitest";
import {
  deleteSubjectWarning, duplicateMessage, extensionOf, formatBytes, groupMaterials, iconKindFor, linkHost, readLastCategory, reportMessages,
  saveLastCategory, summaryText,
} from "./materials";
import type { Material } from "./types";

const m = (id: number, title: string, category: Material["category"], extra: Partial<Material> = {}): Material => ({
  id, subjectId: 1, kind: "file", title, category, storedName: `${title}.pdf`, url: null, size: 100, addedAt: "2026-12-05T10:00:00Z",
  missing: false, ...extra,
});

describe("formatBytes", () => {
  it("uses Б / КБ / МБ / ГБ with a decimal comma", () => {
    expect(formatBytes(0)).toBe("0 Б");
    expect(formatBytes(1023)).toBe("1023 Б");
    expect(formatBytes(1024)).toBe("1 КБ");
    expect(formatBytes(1536)).toBe("1,5 КБ");
    expect(formatBytes(1024 * 1024)).toBe("1 МБ");
    expect(formatBytes(84.2 * 1024 * 1024)).toBe("84,2 МБ");
    expect(formatBytes(1.3 * 1024 ** 3)).toBe("1,3 ГБ");
    expect(formatBytes(500 * 1024 * 1024)).toBe("500 МБ");
  });
  it("never shows 1024 of a unit", () => {
    expect(formatBytes(1024 * 1024 - 10)).toBe("1 МБ");
  });
});

describe("extensions and icons", () => {
  it("extension is lowercase and optional", () => {
    expect(extensionOf("Лекція.PDF")).toBe("pdf");
    expect(extensionOf("a.tar.gz")).toBe("gz");
    expect(extensionOf("noext")).toBe("");
    expect(extensionOf(".hidden")).toBe("");
    expect(extensionOf("trailing.")).toBe("");
    expect(extensionOf(null)).toBe("");
  });
  it("maps extensions to icon kinds", () => {
    expect(iconKindFor("pdf")).toBe("document");
    expect(iconKindFor("docx")).toBe("document");
    expect(iconKindFor("pptx")).toBe("slides");
    expect(iconKindFor("png")).toBe("image");
    expect(iconKindFor("xlsx")).toBe("table");
    expect(iconKindFor("zip")).toBe("archive");
    expect(iconKindFor("c")).toBe("code");
    expect(iconKindFor("xyz")).toBe("file");
    expect(iconKindFor("")).toBe("file");
  });
});

describe("groupMaterials", () => {
  const items = [
    m(1, "Задачі", "other"), m(2, "Лекція 2", "lecture"), m(3, "лекція 1", "lecture"),
    m(4, "Лаба 1", "lab"), m(5, "Практика", "practice"),
  ];
  it("groups in the fixed order and drops empty groups", () => {
    const g = groupMaterials(items, "");
    expect(g.map((x) => x.category)).toEqual(["lecture", "practice", "lab", "other"]);
    expect(g[0].items.map((x) => x.id)).toEqual([2, 3]); // order inside a group is kept
    expect(groupMaterials(items.filter((x) => x.category !== "lab"), "").map((x) => x.category)).toEqual(["lecture", "practice", "other"]);
  });
  it("filters by title, ignoring case and surrounding spaces", () => {
    expect(groupMaterials(items, "  ЛЕКЦІЯ ").flatMap((g) => g.items.map((x) => x.id))).toEqual([2, 3]);
    expect(groupMaterials(items, "лаб").map((g) => g.category)).toEqual(["lab"]);
    expect(groupMaterials(items, "немає такого")).toEqual([]);
  });
  it("searches the title, not the file name", () => {
    const one = [m(9, "Конспект", "other", { storedName: "secret-name.pdf" })];
    expect(groupMaterials(one, "secret")).toEqual([]);
    expect(groupMaterials(one, "конс")).toHaveLength(1);
  });
});

describe("summaryText", () => {
  it("shows only the non-empty parts with correct plurals", () => {
    expect(summaryText({ files: 12, links: 3, totalSize: 84.2 * 1024 * 1024 })).toBe("12 файлів · 3 посилання · 84,2 МБ");
    expect(summaryText({ files: 1, links: 1, totalSize: 2048 })).toBe("1 файл · 1 посилання · 2 КБ");
    expect(summaryText({ files: 3, links: 0, totalSize: 1024 })).toBe("3 файли · 1 КБ");
    expect(summaryText({ files: 0, links: 5, totalSize: 0 })).toBe("5 посилань");
    expect(summaryText({ files: 0, links: 0, totalSize: 0 })).toBe("");
  });
});

describe("linkHost", () => {
  it("shows the host without www", () => {
    expect(linkHost("https://www.example.com/a/b?c=1")).toBe("example.com");
    expect(linkHost("https://moodle.kpi.ua/course/1")).toBe("moodle.kpi.ua");
    expect(linkHost("not a url")).toBe("not a url");
  });
});

describe("duplicate messages", () => {
  const existing = m(1, "Лекція 1", "lecture");
  it("names the existing material and its group", () => {
    expect(duplicateMessage(existing)).toBe("Вже є: Лекція 1 (Лекції)");
  });
  it("reports added, duplicates and refusals separately, in that order", () => {
    const msgs = reportMessages({
      added: [m(2, "A", "lab"), m(3, "B", "lab")],
      duplicates: [{ name: "copy.pdf", existing }],
      failed: [{ name: "setup.exe", message: "Файли типу .exe не додаються" }],
    });
    expect(msgs.map((x) => x.kind)).toEqual(["success", "warning", "error"]);
    expect(msgs[0].text).toBe("Додано 2 матеріали");
    expect(msgs[1].text).toBe("Вже є: Лекція 1 (Лекції)");
    expect(msgs[2].text).toContain("setup.exe");
  });
  it("says nothing about empty parts", () => {
    expect(reportMessages({ added: [], duplicates: [], failed: [] })).toEqual([]);
    expect(reportMessages({ added: [], duplicates: [{ name: "x", existing }], failed: [] }).map((x) => x.kind)).toEqual(["warning"]);
  });
});

describe("last chosen group", () => {
  function stubStorage(initial: Record<string, string> = {}) {
    const data = new Map(Object.entries(initial));
    vi.stubGlobal("localStorage", {
      getItem: (k: string) => data.get(k) ?? null,
      setItem: (k: string, v: string) => void data.set(k, v),
    });
  }
  it("defaults to lectures and remembers a valid choice", () => {
    stubStorage();
    expect(readLastCategory()).toBe("lecture");
    saveLastCategory("lab");
    expect(readLastCategory()).toBe("lab");
  });
  it("ignores an unknown stored value", () => {
    stubStorage({ "materials.lastCategory": "bogus" });
    expect(readLastCategory()).toBe("lecture");
  });
  it("falls back to lectures when storage throws", () => {
    vi.stubGlobal("localStorage", { getItem: () => { throw new Error("blocked"); }, setItem: () => { throw new Error("blocked"); } });
    expect(readLastCategory()).toBe("lecture");
    expect(() => saveLastCategory("lab")).not.toThrow();
  });
});

describe("deleteSubjectWarning", () => {
  it("is null without materials", () => {
    expect(deleteSubjectWarning({ files: 0, links: 0, totalSize: 0 })).toBeNull();
  });
  it("counts files and links together and shows the size of the files", () => {
    expect(deleteSubjectWarning({ files: 2, links: 1, totalSize: 84.2 * 1024 * 1024 })).toBe(
      "У предмета 3 матеріали (84,2 МБ). Їх буде видалено разом з файлами.",
    );
    expect(deleteSubjectWarning({ files: 1, links: 0, totalSize: 2048 })).toBe(
      "У предмета 1 матеріал (2 КБ). Їх буде видалено разом з файлами.",
    );
  });
  it("shows no size when there are only links", () => {
    expect(deleteSubjectWarning({ files: 0, links: 5, totalSize: 0 })).toBe(
      "У предмета 5 матеріалів. Їх буде видалено разом з файлами.",
    );
  });
});
