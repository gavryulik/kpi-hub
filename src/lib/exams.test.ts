import { describe, expect, it } from "vitest";
import { countdown, examDay, examLine, examTime, examWhen, groupExamsByDate, nextExam, unboundExamDisciplines, examTitle, eventLabel, nextExamTitle } from "./exams";
import type { Exam } from "./types";

const exam = (over: Partial<Exam> = {}): Exam => ({
  id: 1, source: "kpi", discipline: "Алгоритми та структури даних", shortName: null, kind: "exam",
  startsAt: "2026-12-21T10:20:00Z", hasTime: true, dateRaw: "", room: "304", lecturer: null, retake: false, status: "active",
  changedAt: null, changed: false, prevStartsAt: null, prevRoom: null, subjectId: 1, daysLeft: 3, upcoming: true, ...over,
});

describe("groupExamsByDate", () => {
  it("groups by Kyiv date, earliest first, unreadable dates last", () => {
    const g = groupExamsByDate([
      exam({ id: 1, startsAt: "2026-12-22T08:00:00Z" }),
      exam({ id: 2, startsAt: null }),
      exam({ id: 3, startsAt: "2026-12-21T07:00:00Z" }),
      exam({ id: 4, startsAt: "2026-12-21T12:00:00Z" }),
    ]);
    expect(g.map((d) => [d.date, d.items.map((e) => e.id)])).toEqual([
      ["2026-12-21", [3, 4]], ["2026-12-22", [1]], [null, [2]],
    ]);
  });
  it("puts late evening UTC on the next Kyiv day", () => {
    expect(groupExamsByDate([exam({ startsAt: "2026-12-21T22:30:00Z" })])[0].date).toBe("2026-12-22");
  });
});

describe("formatting", () => {
  it("time only when the API had one", () => {
    expect(examTime(exam())).toBe("12:20");
    expect(examTime(exam({ hasTime: false }))).toBe("");
    expect(examWhen(exam({ startsAt: null, dateRaw: "колись" }))).toBe("колись");
    expect(examWhen(exam({ startsAt: null, dateRaw: "" }))).toBe("дата невідома");
  });
  it("the day alone for the subject page (BUG-06)", () => {
    expect(examDay(exam())).toMatch(/^[а-яії']+, \d\d\.\d\d$/);
    expect(examDay(exam())).toBe(examWhen(exam({ hasTime: false })));
    expect(examDay(exam({ startsAt: null, dateRaw: "колись" }))).toBe("колись");
  });
  it("countdown uses plural forms", () => {
    expect(countdown(0)).toBe("сьогодні");
    expect(countdown(1)).toBe("завтра");
    expect(countdown(3)).toBe("через 3 дні");
    expect(countdown(5)).toBe("через 5 днів");
    expect(countdown(21)).toBe("через 21 день");
    expect(countdown(-1)).toBe("минуло");
    expect(countdown(null)).toBe("");
  });
  it("a one-line summary for the «Сьогодні» card", () => {
    expect(examLine(exam(), { name: "Алгоритми", shortName: "АСД" })).toBe("Екзамен з АСД через 3 дні, 12:20, ауд. 304");
    expect(examLine(exam({ kind: "unknown", room: null, hasTime: false }), undefined)).toBe("Іспит/залік з Алгоритми та структури даних через 3 дні");
  });
});

describe("helpers", () => {
  it("nextExam and unbound disciplines", () => {
    const list = [exam({ id: 1 }), exam({ id: 2, subjectId: null }), exam({ id: 3, subjectId: null, discipline: "Х", status: "cancelled" })];
    expect(nextExam(list, 2)?.id).toBe(2);
    expect(nextExam(list, null)).toBeUndefined();
    expect(unboundExamDisciplines(list)).toEqual(["Алгоритми та структури даних"]);
  });
});

describe("examTitle", () => {
  it("is the full name once: the subject's, else the discipline of the schedule", () => {
    expect(examTitle(exam(), { name: "Алгоритми та структури даних" })).toBe("Алгоритми та структури даних");
    expect(examTitle(exam({ shortName: "АСД" }), undefined)).toBe("Алгоритми та структури даних");
  });
});


describe("retakes", () => {
  it("names a retake without a type for what it is", () => {
    expect(eventLabel(exam({ kind: "unknown", retake: true }))).toBe("Перескладання");
    expect(eventLabel(exam({ kind: "credit", retake: true }))).toBe("Залік");
    expect(eventLabel(exam({ kind: "unknown" }))).toBe("Іспит/залік");
    expect(examLine(exam({ kind: "unknown", retake: true, room: null, hasTime: false }), { name: "Фізика", shortName: null }))
      .toBe("Перескладання з Фізика через 3 дні");
  });
});

describe("nextExamTitle", () => {
  it("says «екзамен» only for an exam", () => {
    expect(nextExamTitle(exam())).toBe("Найближчий екзамен");
    for (const kind of ["credit", "consultation", "unknown"] as const) {
      expect(nextExamTitle(exam({ kind }))).toBe("Найближча подія сесії");
    }
  });
});
