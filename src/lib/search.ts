import { t } from "@/i18n/uk";
import type { SearchGroup, SearchHit, SearchPage } from "./types";

/** The sections of the app, searchable by their titles. */
export const appPages = (): SearchPage[] => [
  { path: "/", title: t("nav.today") },
  { path: "/schedule", title: t("nav.schedule") },
  { path: "/tasks", title: t("nav.tasks") },
  { path: "/rating", title: t("nav.rating") },
  { path: "/subjects", title: t("nav.subjects") },
  { path: "/settings", title: t("nav.settings") },
  { path: "/about", title: t("nav.about") },
];

/** Hits come already grouped and ordered; this only cuts them into titled blocks. */
export function groupHits(hits: SearchHit[]): { group: SearchGroup; title: string; hits: SearchHit[] }[] {
  const out: { group: SearchGroup; title: string; hits: SearchHit[] }[] = [];
  for (const hit of hits) {
    const last = out[out.length - 1];
    if (last?.group === hit.group) last.hits.push(hit);
    else out.push({ group: hit.group, title: t(`search.groups.${hit.group}`), hits: [hit] });
  }
  return out;
}

export function hitRoute(hit: SearchHit): string {
  switch (hit.group) {
    case "subject": return `/subjects/${hit.id}`;
    case "work": return `/subjects/${hit.subjectId}?tab=assignments&work=${hit.id}`;
    case "material": return `/subjects/${hit.subjectId}?tab=materials`;
    case "exam": return "/schedule?tab=session";
    // a ticked one is on the «Здані» list
    case "deadline": return `/tasks?mode=dated${hit.status === "done" ? "&done=1" : ""}`;
    case "page": return hit.path ?? "/";
  }
}

/** Arrow keys: the selection wraps at both ends. */
export const moveSelection = (index: number, delta: number, count: number): number =>
  count === 0 ? 0 : (index + delta + count) % count;

export const isSearchShortcut = (e: Pick<KeyboardEvent, "code" | "metaKey" | "ctrlKey" | "altKey" | "shiftKey">): boolean =>
  e.code === "KeyK" && (e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey;

const RECENT_KEY = "kpi-hub.recent-subjects";
const RECENT_MAX = 5;

export const rememberRecent = (recent: number[], id: number): number[] =>
  [id, ...recent.filter((x) => x !== id)].slice(0, RECENT_MAX);

/** Which subjects were opened lately. A convenience of this computer, so it lives in the WebView. */
export function recentSubjects(): number[] {
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
    return Array.isArray(stored) ? stored.filter((x): x is number => typeof x === "number") : [];
  } catch {
    return [];
  }
}

export function noteSubjectOpened(id: number): void {
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(rememberRecent(recentSubjects(), id)));
  } catch (e) {
    console.error("recent subjects not stored", e);
  }
}
