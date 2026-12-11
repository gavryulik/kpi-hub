import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router-dom";
import { describe, expect, it } from "vitest";
import Sidebar from "@/components/Sidebar";
import { TooltipProvider } from "@/components/ui/tooltip";
import { MAIN_STEPS, PAGE_STEPS, TOUR_PAGES } from "./tour";
import { LEGACY_ROUTES, TASK_MODES, TASK_VIEWS, modeFromParam, tasksEmpty } from "./tasks";

const sidebar = () => renderToStaticMarkup(<MemoryRouter><TooltipProvider><Sidebar /></TooltipProvider></MemoryRouter>);

describe("«Завдання»", () => {
  it("replaces both «Дедлайни» and «Усі роботи» in the side menu", () => {
    const html = sidebar();
    const at = (href: string) => html.indexOf(`href="${href}"`);
    expect(at("/tasks")).toBeGreaterThan(at("/schedule"));
    expect(at("/rating")).toBeGreaterThan(at("/tasks"));
    expect([at("/deadlines"), at("/works")]).toEqual([-1, -1]);
    expect(html).toContain("Завдання");
    expect(html).not.toContain("Дедлайни");
  });

  it("takes over the old address of «Дедлайни», showing what that page showed: the dated ones", () => {
    expect(LEGACY_ROUTES).toContainEqual({ from: "/deadlines", to: "/tasks?mode=dated" });
    expect(modeFromParam("dated")).toBe("dated");
  });

  it("opens with «Усі» unless the address names a mode", () => {
    expect(TASK_MODES).toEqual(["all", "week", "dated", "undated"]);
    expect([modeFromParam(null), modeFromParam("nonsense"), modeFromParam("week")]).toEqual(["all", "all", "week"]);
  });

  it("can be read by subject or by date", () => {
    expect(TASK_VIEWS).toEqual(["subjects", "date"]);
  });

  it("has its own empty text for every mode, and another for an app with nothing in it", () => {
    expect(TASK_MODES.map((m) => tasksEmpty(m, 5))).toEqual([
      "Усе здано",
      "Немає завдань з дедлайном цього тижня",
      "Немає незакритих завдань з дедлайном",
      "Немає незданих робіт без дедлайну",
    ]);
    for (const m of TASK_MODES) expect(tasksEmpty(m, 0)).toBe("Завдань поки немає");
  });

  it("«Здані» has one empty text whatever the mode, «Активні» keeps its own", () => {
    for (const m of TASK_MODES) expect(tasksEmpty(m, 5, true)).toBe("Ще немає зданих робіт");
    expect(tasksEmpty("all", 5, false)).toBe("Усе здано");
    expect(tasksEmpty("week", 0, true)).toBe("Завдань поки немає"); // an empty app is not «nothing handed in yet»
  });

  it("has one page tour, with the view switch and the add button", () => {
    expect(TOUR_PAGES).toContain("tasks");
    expect(TOUR_PAGES).not.toContain("deadlines");
    expect(PAGE_STEPS.tasks.map((s) => s.id)).toEqual(["mode", "view", "filters", "add", "list", "empty"]);
    expect(MAIN_STEPS.map((s) => s.id)).not.toContain("deadlines");
  });
});
