import { describe, expect, it } from "vitest";
import { subjectInitials } from "./subjects";

describe("subjectInitials", () => {
  it("prefers short name", () => expect(subjectInitials({ name: "Алгоритми", shortName: "АСД" })).toBe("АСД"));
  it("a suggested short name of 4 letters is shown whole", () => {
    expect(subjectInitials({ name: "Філософія", shortName: "Філо" })).toBe("Філо");
    expect(subjectInitials({ name: "Основи проєктування інформаційних систем", shortName: "ОПІС" })).toBe("ОПІС");
    expect(subjectInitials({ name: "Фізика", shortName: "Фізика" })).toBe("Фізи");
  });
  it("uses word initials", () => expect(subjectInitials({ name: "математичний аналіз", shortName: null })).toBe("МА"));
  it("single word", () => expect(subjectInitials({ name: "Фізика", shortName: null })).toBe("ФІ"));
});
