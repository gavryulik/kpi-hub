import { describe, expect, it } from "vitest";
import { groupChangeDialog, groupDecision } from "./groupChange";
import type { GroupChangePreview } from "./types";

const p = (over: Partial<GroupChangePreview> = {}): GroupChangePreview =>
  ({ subjects: 3, works: 12, materials: 5, names: ["Хімія", "ОП", "Фізика"], kept: 2, manual: 1, ...over });

describe("groupChangeDialog", () => {
  it("with old subjects: what goes with numbers, what stays, three ways", () => {
    const d = groupChangeDialog(p(), "ЯЯ-11");
    expect(d.title).toBe("Змінити групу на ЯЯ-11?");
    expect(d.description).toContain("немає в розкладі ЯЯ-11: Хімія, ОП, Фізика.");
    expect(d.description).toContain("Буде видалено 3 предмети, 12 робіт і 5 матеріалів (з файлами)");
    expect(d.description).toContain("Не видаляються предмети, які є і в новому розкладі: 2 предмети.");
    expect(d.description).toContain("Створені вами предмети не видаляються: 1 предмет.");
    expect(d.description).toContain("резервну копію");
    expect(d.description).toContain("для нової групи їх буде запитано знову");
    expect(d.confirmLabel).toBe("Змінити групу й видалити старі предмети");
    expect(d.secondaryLabel).toBe("Змінити групу, але залишити старі предмети");
  });

  it("leaves out the lines with nothing to say", () => {
    const d = groupChangeDialog(p({ subjects: 1, works: 0, materials: 0, names: ["Хімія"], kept: 0, manual: 0 }), "ЯЯ-11");
    expect(d.description).toContain("Буде видалено 1 предмет, 0 робіт і 0 матеріалів");
    expect(d.description).not.toContain("які є і в новому розкладі");
    expect(d.description).not.toContain("Створені вами");
  });

  it("«Буде видалено» takes the accusative: 1 роботу, 21 роботу, 11 робіт", () => {
    expect(groupChangeDialog(p({ works: 1 }), "ЯЯ-11").description).toContain("1 роботу і");
    expect(groupChangeDialog(p({ works: 21 }), "ЯЯ-11").description).toContain("21 роботу і");
    expect(groupChangeDialog(p({ works: 11 }), "ЯЯ-11").description).toContain("11 робіт і");
  });

  it("with nothing to delete: just «Змінити групу», no second way", () => {
    const d = groupChangeDialog(p({ subjects: 0, works: 0, materials: 0, names: [] }), "ЯЯ-11");
    expect(d.confirmLabel).toBe("Змінити групу");
    expect(d.secondaryLabel).toBeUndefined();
    expect(d.description).toContain("збережуться");
    expect(d.description).not.toContain("резервну копію");
  });

  it("uses the plain hyphen only", () => {
    const d = groupChangeDialog(p(), "ЯЯ-11");
    expect(`${d.title}${d.description}${d.confirmLabel}${d.secondaryLabel}`).not.toMatch(/[—–]/);
  });
});

describe("groupDecision", () => {
  it("maps the three buttons", () => {
    expect(groupDecision("confirm", p())).toBe("remove");
    expect(groupDecision("secondary", p())).toBe("keep");
    expect(groupDecision("cancel", p())).toBe("cancel");
  });
  it("«Змінити групу» with nothing to delete deletes nothing", () => {
    expect(groupDecision("confirm", p({ subjects: 0 }))).toBe("keep");
  });
});
