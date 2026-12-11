import { describe, expect, it } from "vitest";
import { fileKind, normalizeText } from "./extractText";

describe("fileKind", () => {
  it("recognizes supported files by name or type", () => {
    expect(fileKind("Силабус АСД.PDF")).toBe("pdf");
    expect(fileKind("x", "application/pdf")).toBe("pdf");
    expect(fileKind("syllabus.docx")).toBe("docx");
    expect(fileKind("x", "application/vnd.openxmlformats-officedocument.wordprocessingml.document")).toBe("docx");
    expect(fileKind("notes.txt")).toBe("text");
    expect(fileKind("readme.md")).toBe("text");
    expect(fileKind("photo.png", "image/png")).toBeNull();
    expect(fileKind("old.doc")).toBeNull();
  });
});

describe("normalizeText", () => {
  it("collapses spaces and blank lines but keeps paragraphs", () => {
    expect(normalizeText("  Лабораторні   роботи \r\n\r\n\r\n\r\nКонтрольна робота  ")).toBe(
      "Лабораторні роботи\n\nКонтрольна робота",
    );
    expect(normalizeText("a \n b")).toBe("a\nb");
    expect(normalizeText("   ")).toBe("");
  });
});
