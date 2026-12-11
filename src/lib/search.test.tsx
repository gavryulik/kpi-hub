import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router-dom";
import { describe, expect, it } from "vitest";
import Sidebar from "@/components/Sidebar";
import { TooltipProvider } from "@/components/ui/tooltip";
import { appPages, groupHits, hitRoute, isSearchShortcut, moveSelection, rememberRecent } from "./search";
import { MAIN_STEPS } from "./tour";
import type { SearchHit } from "./types";

const hit = (group: SearchHit["group"], id: number, over: Partial<SearchHit> = {}): SearchHit => ({
  group, id, subjectId: null, title: `${group} ${id}`, kind: null, number: null, status: null, date: null, path: null, archived: false, ...over,
});

describe("search results", () => {
  it("are split into titled groups in the order they came", () => {
    const groups = groupHits([hit("subject", 1), hit("work", 2), hit("work", 3), hit("deadline", 5), hit("exam", 4), hit("page", 0)]);
    expect(groups.map((g) => [g.title, g.hits.length])).toEqual([["Предмети", 1], ["Роботи", 2], ["Власні дедлайни", 1], ["Сесія", 1], ["Сторінки", 1]]);
  });

  it("lead where they should", () => {
    expect(hitRoute(hit("subject", 7))).toBe("/subjects/7");
    expect(hitRoute(hit("work", 9, { subjectId: 7 }))).toBe("/subjects/7?tab=assignments&work=9");
    expect(hitRoute(hit("material", 2, { subjectId: 7 }))).toBe("/subjects/7?tab=materials");
    expect(hitRoute(hit("exam", 3))).toBe("/schedule?tab=session");
    expect(hitRoute(hit("deadline", 4))).toBe("/tasks?mode=dated");
    expect(hitRoute(hit("deadline", 4, { status: "done" }))).toBe("/tasks?mode=dated&done=1");
    expect(hitRoute(hit("page", 0, { path: "/about" }))).toBe("/about");
  });

  it("the arrows go round the list", () => {
    expect([moveSelection(0, 1, 3), moveSelection(2, 1, 3), moveSelection(0, -1, 3), moveSelection(0, 1, 0)]).toEqual([1, 0, 2, 0]);
  });

  it("offer every section of the app", () => {
    expect(appPages().map((p) => p.path)).toEqual(["/", "/schedule", "/tasks", "/rating", "/subjects", "/settings", "/about"]);
  });

  it("remember the last opened subjects, newest first, without repeats", () => {
    expect(rememberRecent([1, 2, 3, 4, 5], 3)).toEqual([3, 1, 2, 4, 5]);
    expect(rememberRecent([1, 2, 3, 4, 5], 6)).toEqual([6, 1, 2, 3, 4]);
  });
});

describe("opening the search", () => {
  const key = (over: Partial<KeyboardEvent>) => ({ code: "KeyK", metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...over });

  it("Cmd or Ctrl + K, by the key itself so a Ukrainian layout works too", () => {
    expect(isSearchShortcut(key({ metaKey: true }))).toBe(true);
    expect(isSearchShortcut(key({ ctrlKey: true }))).toBe(true);
    expect(isSearchShortcut(key({}))).toBe(false);
    expect(isSearchShortcut(key({ ctrlKey: true, shiftKey: true }))).toBe(false);
  });

  it("has a visible row above the sections", () => {
    const html = renderToStaticMarkup(<MemoryRouter><TooltipProvider><Sidebar /></TooltipProvider></MemoryRouter>);
    expect(html).toContain("Пошук…");
    expect(html.indexOf('data-tour="search"')).toBeGreaterThan(-1);
    expect(html.indexOf('data-tour="search"')).toBeLessThan(html.indexOf('data-tour="nav-today"'));
  });

  it("is the first step of the main tour", () => {
    expect(MAIN_STEPS[0].id).toBe("search");
  });
});
