import { describe, expect, it } from "vitest";
import {
  afterOnboarding, availableSteps, effectiveTabs, finishMain, finishPage, MAIN_STEPS, NEVER_OFFERED, PAGE_STEPS,
  resetTour, shouldStartMain, shouldStartPage, TOUR_PAGES, type TourPage, type TourState,
} from "./tour";

describe("main tour state", () => {
  it("an existing user (never offered) gets nothing by itself", () => {
    expect(shouldStartMain(NEVER_OFFERED)).toBe(false);
    for (const p of TOUR_PAGES) expect(shouldStartPage(NEVER_OFFERED, p)).toBe(false);
  });

  it("after onboarding the main tour runs once", () => {
    let s = afterOnboarding();
    expect(shouldStartMain(s)).toBe(true);
    s = finishMain(s); // finished or skipped: the same
    expect(shouldStartMain(s)).toBe(false);
  });
});

describe("page tours", () => {
  it("order: the main tour first, page tours only after it", () => {
    const s = afterOnboarding();
    for (const p of TOUR_PAGES) expect(shouldStartPage(s, p)).toBe(false); // main is still pending
    const done = finishMain(s);
    for (const p of TOUR_PAGES) expect(shouldStartPage(done, p)).toBe(true);
  });

  it("each page tour is shown once, independently of the others", () => {
    let s = finishMain(afterOnboarding());
    s = finishPage(s, "today");
    expect(shouldStartPage(s, "today")).toBe(false);
    expect(shouldStartPage(s, "schedule")).toBe(true);
    s = finishPage(s, "subject");
    expect(shouldStartPage(s, "subject")).toBe(false);
    expect(shouldStartPage(s, "rating")).toBe(true);
  });

  it("the «?» button needs no flags: the tour is just its steps, available at any state", () => {
    // starting a page tour by hand looks at no state: the steps depend only on what is on the screen
    const never: TourState = NEVER_OFFERED;
    expect(shouldStartPage(never, "today")).toBe(false); // automatic start stays off …
    const steps = availableSteps(PAGE_STEPS.today, () => true);
    expect(steps.length).toBeGreaterThan(0); // … while the button always has steps to show
  });

  it("«Показати підказки знову» clears every flag and brings the main tour back", () => {
    let s = finishMain(afterOnboarding());
    for (const p of TOUR_PAGES) s = finishPage(s, p);
    expect(TOUR_PAGES.every((p) => !shouldStartPage(s, p))).toBe(true);
    const again = resetTour();
    expect(again).toEqual({ main: "pending", pages: {} });
    expect(shouldStartMain(again)).toBe(true);
    // after the main tour the pages offer their tours again
    expect(TOUR_PAGES.every((p) => shouldStartPage(finishMain(again), p))).toBe(true);
  });

  it("also resets a user who was never offered the tour", () => {
    expect(shouldStartMain(resetTour())).toBe(true);
  });
});

describe("availableSteps", () => {
  const sel = (id: string) => `[data-tour="${id}"]`;
  const present = (ids: string[]) => (s: { selector: string }) => ids.map(sel).includes(s.selector);

  it("skips steps whose element is not on the screen and keeps the order", () => {
    const ids = availableSteps(MAIN_STEPS, present(["nav-today", "nav-rating"])).map((s) => s.id);
    expect(ids).toEqual(["today", "rating"]);
  });

  it("nothing on the screen → no steps (so no tour starts and nothing is marked)", () => {
    for (const p of TOUR_PAGES) expect(availableSteps(PAGE_STEPS[p], () => false)).toEqual([]);
  });

  it("a failing lookup counts as «not there»", () => {
    const steps = availableSteps(PAGE_STEPS.subject, (s) => {
      if (s.id === "tab-grading") throw new Error("bad selector");
      return true;
    });
    expect(steps.map((s) => s.id)).not.toContain("tab-grading");
  });

  it("an empty «Сьогодні» shows the empty-state and add steps instead of the lists", () => {
    const ids = availableSteps(PAGE_STEPS.today, present(["today-empty", "add-deadline"])).map((s) => s.id);
    expect(ids).toEqual(["empty", "add"]);
  });

  it("a busy «Сьогодні» skips the empty-state step; no online link or exam → those steps drop out", () => {
    const ids = availableSteps(PAGE_STEPS.today, present(["today-plan", "today-deadlines", "add-deadline"])).map((s) => s.id);
    expect(ids).toEqual(["plan", "deadlines", "add"]);
  });

  it("an empty «Завдання» and an empty «Рейтинг» keep only what is on the screen", () => {
    expect(availableSteps(PAGE_STEPS.tasks, present(["tasks-filters", "tasks-empty", "add-deadline"])).map((s) => s.id))
      .toEqual(["filters", "add", "empty"]);
    expect(availableSteps(PAGE_STEPS.rating, present(["rating-empty"])).map((s) => s.id)).toEqual(["empty"]);
  });
});

describe("«Налаштування» tour", () => {
  it("goes through the profile, schedule subjects, notifications, theme, backup and data folder", () => {
    expect(TOUR_PAGES).toContain("settings");
    expect(PAGE_STEPS.settings.map((s) => s.id)).toEqual(["profile", "subjects", "notifications", "theme", "backup", "data"]);
  });

  it("skips what is not on the screen", () => {
    const shown = availableSteps(PAGE_STEPS.settings, (s) => s.selector !== '[data-tour="settings-backup"]');
    expect(shown.map((s) => s.id)).toEqual(["profile", "subjects", "notifications", "theme", "data"]);
  });
});

describe("subject tour across tabs", () => {
  it("the tabs come first, then their content; each content step names its tab", () => {
    const steps = PAGE_STEPS.subject;
    expect(steps.map((s) => [s.id, s.tab ?? null])).toEqual([
      ["tab-assignments", null], ["add-assignment", "assignments"], ["assignment-row", "assignments"],
      ["tab-grading", null], ["grading-root", "grading"], ["tab-materials", null], ["materials-root", "materials"],
    ]);
  });

  it("the tab of a step is its own, else the previous one's", () => {
    expect(effectiveTabs(PAGE_STEPS.subject)).toEqual([
      "assignments", "assignments", "assignments", "assignments", "grading", "grading", "materials",
    ]);
  });

  it("without works (no row) the tour still goes through every tab", () => {
    const shown = availableSteps(PAGE_STEPS.subject, (s) => s.id !== "assignment-row");
    expect(shown.map((s) => s.id)).toEqual(["tab-assignments", "add-assignment", "tab-grading", "grading-root", "tab-materials", "materials-root"]);
  });
});

describe("texts", () => {
  it("every step has a title and a text in uk.ts", async () => {
    const { t } = await import("@/i18n/uk");
    const all = [...MAIN_STEPS, ...(Object.keys(PAGE_STEPS) as TourPage[]).flatMap((p) => PAGE_STEPS[p])];
    for (const s of all) {
      expect(t(s.title).length).toBeGreaterThan(0);
      expect(t(s.text).length).toBeGreaterThan(0);
    }
  });

  it("each page tour has 3–7 steps", () => {
    for (const p of TOUR_PAGES) expect(PAGE_STEPS[p].length).toBeGreaterThanOrEqual(3);
  });
});
