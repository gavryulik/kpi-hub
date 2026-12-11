import type { TextKey } from "@/i18n/uk";

/**
 * Tour state (stored in `settings`, key `tour`).
 * `main === null` means the tour was never offered: an existing user after an update lands here,
 * so nothing starts by itself. It becomes `"pending"` only after onboarding or «Показати підказки знову».
 */
export type TourPage = "today" | "schedule" | "rating" | "subject" | "settings" | "tasks";
export const TOUR_PAGES: TourPage[] = ["today", "schedule", "rating", "subject", "settings", "tasks"];
export type SubjectTab = "assignments" | "grading" | "materials";

/**
 * Tour state (stored in `settings`, key `tour`).
 * `main === null` means the tour was never offered: an existing user after an update lands here,
 * so nothing starts by itself. It becomes `"pending"` only after onboarding or «Показати підказки знову».
 * `pages[p]` — the mini-tour of page `p` has been shown.
 */
export interface TourState {
  main: "pending" | "done" | null;
  pages: Partial<Record<TourPage, boolean>>;
}

export const NEVER_OFFERED: TourState = { main: null, pages: {} };

/** First run: the main tour is due; the page mini-tours wait for the first visit to each page. */
export const afterOnboarding = (): TourState => ({ main: "pending", pages: {} });
/** «Показати підказки знову»: every flag is cleared and the main tour is due again. */
export const resetTour = afterOnboarding;

export const shouldStartMain = (s: TourState) => s.main === "pending";
/**
 * A page tour starts on its own once per page, only for users who went through (or restarted) the tour,
 * and never before the main tour is over. The «?» button ignores all of this.
 */
export const shouldStartPage = (s: TourState, page: TourPage) => s.main === "done" && !s.pages[page];

export const finishMain = (s: TourState): TourState => ({ ...s, main: "done" });
export const finishPage = (s: TourState, page: TourPage): TourState => ({ ...s, pages: { ...s.pages, [page]: true } });

export interface TourStep {
  id: string;
  /** CSS selector of the element to highlight (`data-tour="…"`). */
  selector: string;
  title: TextKey;
  text: TextKey;
  side?: "top" | "right" | "bottom" | "left";
  /** Subject page: the tab this element lives in (the tour switches to it). */
  tab?: SubjectTab;
}

export const MAIN_STEPS: TourStep[] = [
  { id: "search", selector: '[data-tour="search"]', title: "tour.search.title", text: "tour.search.text", side: "right" },
  { id: "today", selector: '[data-tour="nav-today"]', title: "tour.today.title", text: "tour.today.text", side: "right" },
  { id: "schedule", selector: '[data-tour="nav-schedule"]', title: "tour.schedule.title", text: "tour.schedule.text", side: "right" },
  { id: "rating", selector: '[data-tour="nav-rating"]', title: "tour.rating.title", text: "tour.rating.text", side: "right" },
  { id: "subjects", selector: '[data-tour="subjects"]', title: "tour.subjects.title", text: "tour.subjects.text", side: "right" },
  { id: "settings", selector: '[data-tour="nav-settings"]', title: "tour.settings.title", text: "tour.settings.text", side: "right" },
  { id: "profile", selector: '[data-tour="profile"]', title: "tour.profile.title", text: "tour.profile.text", side: "right" },
];

type Side = NonNullable<TourStep["side"]>;

function step(page: TourPage, id: string, selector: string, side: Side = "bottom", tab?: SubjectTab): TourStep {
  return {
    id, selector, side, tab,
    title: `tour.pages.${page}.${id}.title` as TextKey,
    text: `tour.pages.${page}.${id}.text` as TextKey,
  };
}

/**
 * Mini-tours of the pages. Steps whose element is missing are skipped, so empty states and
 * data-dependent blocks (online link, exam card, list rows) simply drop out; the empty-state steps
 * take their place.
 */
export const PAGE_STEPS: Record<TourPage, TourStep[]> = {
  today: [
    step("today", "plan", '[data-tour="today-plan"]'),
    step("today", "link", '[data-tour="lesson-link"]'),
    step("today", "exam", '[data-tour="next-exam"]'),
    step("today", "deadlines", '[data-tour="today-deadlines"]'),
    step("today", "empty", '[data-tour="today-empty"]'),
    step("today", "add", '[data-tour="add-deadline"]', "left"),
  ],
  schedule: [
    step("schedule", "mode", '[data-tour="schedule-mode"]'),
    step("schedule", "weeks", '[data-tour="schedule-weeks"]'),
    step("schedule", "lesson", '[data-tour="lesson-row"]'),
    step("schedule", "add", '[data-tour="schedule-add"]', "left"),
    step("schedule", "refresh", '[data-tour="schedule-refresh"]', "left"),
    step("schedule", "empty", '[data-tour="schedule-empty"]'),
  ],
  rating: [
    step("rating", "list", '[data-tour="rating-list"]'),
    step("rating", "points", '[data-tour="rating-points"]'),
    step("rating", "admission", '[data-tour="rating-admission"]'),
    step("rating", "row", '[data-tour="rating-row"]'),
    step("rating", "empty", '[data-tour="rating-empty"]'),
  ],
  tasks: [
    step("tasks", "mode", '[data-tour="tasks-mode"]'),
    step("tasks", "view", '[data-tour="tasks-view"]'),
    step("tasks", "filters", '[data-tour="tasks-filters"]'),
    step("tasks", "add", '[data-tour="add-deadline"]', "left"),
    step("tasks", "list", '[data-tour="tasks-list"]', "top"),
    step("tasks", "empty", '[data-tour="tasks-empty"]'),
  ],
  settings: [
    step("settings", "profile", '[data-tour="settings-profile"]'),
    step("settings", "subjects", '[data-tour="settings-subjects"]', "top"),
    step("settings", "notifications", '[data-tour="settings-notifications"]'),
    step("settings", "theme", '[data-tour="settings-theme"]'),
    step("settings", "backup", '[data-tour="settings-backup"]', "top"),
    step("settings", "data", '[data-tour="settings-data"]', "top"),
  ],
  // Tabs first, then what is inside each of them. Content of a tab that is not open yet is
  // assumed to exist when its tab button does (the runner opens the tab on the way).
  subject: [
    { id: "tab-assignments", selector: '[data-tour="tab-assignments"]', title: "tour.assignments.title", text: "tour.assignments.text", side: "bottom" },
    step("subject", "add-assignment", '[data-tour="add-assignment"]', "left", "assignments"),
    step("subject", "assignment-row", '[data-tour="assignment-row"]', "bottom", "assignments"),
    { id: "tab-grading", selector: '[data-tour="tab-grading"]', title: "tour.grading.title", text: "tour.grading.text", side: "bottom" },
    step("subject", "grading-root", '[data-tour="grading-root"]', "top", "grading"),
    { id: "tab-materials", selector: '[data-tour="tab-materials"]', title: "tour.materials.title", text: "tour.materials.text", side: "bottom" },
    step("subject", "materials-root", '[data-tour="materials-root"]', "top", "materials"),
  ],
};

/** The tab a step is shown in: its own, else the previous step's, else the first tab. */
export function effectiveTabs(steps: TourStep[]): SubjectTab[] {
  let cur: SubjectTab = "assignments";
  return steps.map((s) => (cur = s.tab ?? cur));
}

/** Steps whose element is on the screen right now; the rest are skipped (narrow window, empty state, not loaded). */
export function availableSteps<T extends { selector: string }>(steps: T[], isShown: (step: T) => boolean): T[] {
  return steps.filter((s) => {
    try {
      return isShown(s);
    } catch {
      return false;
    }
  });
}

/** Is there a visible element for the selector (not hidden, has a size)? */
export function isShownInDom(selector: string): boolean {
  const el = document.querySelector(selector);
  if (!(el instanceof HTMLElement)) return false;
  const r = el.getBoundingClientRect();
  return r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== "hidden";
}
