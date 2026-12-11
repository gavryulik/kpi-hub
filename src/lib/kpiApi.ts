/**
 * KPI schedule API — the same endpoints schedule.kpi.ua uses.
 * Requests go through the WebView's fetch on purpose: the API rejects non-browser clients,
 * and it explicitly allows cross-origin browser requests (Access-Control-Allow-Origin: *).
 */
import { t } from "@/i18n/uk";
import { invoke } from "@tauri-apps/api/core";
import type { ExamsFetch, KpiGroup } from "./types";

const API = "https://api.campus.kpi.ua";
const TIMEOUT_MS = 15_000;

export class ScheduleError extends Error {}

/**
 * The simulation stand of a debug build (`KPIHUB_FAKE_SCHEDULE`, `docs/semesters.md`): the file
 * answers instead of the API. A release build always gets `null` and asks the real API.
 */
interface Simulation {
  groups?: KpiGroup[];
  currentWeek?: 1 | 2 | null;
  lessons?: unknown;
  exams?: unknown;
}
async function simulation(): Promise<Simulation | null> {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return null;
  let text: string | null;
  try {
    text = await invoke<string | null>("simulation_data");
  } catch (e) {
    throw new ScheduleError(String(e));
  }
  return text === null ? null : (json(text) as Simulation);
}

async function get(url: string): Promise<string> {
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), TIMEOUT_MS);
  let res: Response;
  try {
    res = await fetch(url, { signal: ctrl.signal, headers: { Accept: "application/json" } });
  } catch (e) {
    throw new ScheduleError(
      (e as Error).name === "AbortError" ? t("schedule.errors.timeout") : t("schedule.errors.offline"),
    );
  } finally {
    clearTimeout(timer);
  }
  if (!res.ok) throw new ScheduleError(t("schedule.errors.server", { status: res.status }));
  return res.text();
}

function json(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    throw new ScheduleError(t("schedule.errors.badData"));
  }
}

/** ~2200 groups: [{id, name, faculty}]. Redirects to cdn.cloud.kpi.ua. */
export async function fetchGroups(): Promise<KpiGroup[]> {
  const sim = await simulation();
  const data = sim ? sim.groups : json(await get(`${API}/schedule/groups`));
  if (!Array.isArray(data)) throw new ScheduleError(t("schedule.errors.badData"));
  return data
    .filter((g): g is KpiGroup => typeof g?.id === "number" && typeof g?.name === "string")
    .map((g) => ({ id: g.id, name: g.name, faculty: typeof g.faculty === "string" ? g.faculty : "" }));
}

/** Raw lessons JSON; parsed and stored by the Rust side. */
export async function fetchLessonsRaw(groupId: number): Promise<{ raw: string; pairs: number }> {
  const sim = await simulation();
  const raw = sim ? JSON.stringify(sim.lessons) : await get(`${API}/schedule/lessons?groupId=${encodeURIComponent(groupId)}`);
  return { raw, pairs: countPairs(json(raw)) };
}

/** 1 or 2, or null if unavailable (non-fatal: lesson dates give a fallback). */
export async function fetchCurrentWeek(): Promise<1 | 2 | null> {
  try {
    const sim = await simulation();
    const d = (sim ?? json(await get(`${API}/time/current`))) as { currentWeek?: unknown };
    return d.currentWeek === 1 || d.currentWeek === 2 ? d.currentWeek : null;
  } catch {
    return null;
  }
}

export function countPairs(data: unknown): number {
  const d = data as { scheduleFirstWeek?: { pairs?: unknown[] }[]; scheduleSecondWeek?: { pairs?: unknown[] }[] };
  if (!Array.isArray(d?.scheduleFirstWeek) || !Array.isArray(d?.scheduleSecondWeek)) {
    throw new ScheduleError(t("schedule.errors.badData"));
  }
  return [...d.scheduleFirstWeek, ...d.scheduleSecondWeek].reduce((n, day) => n + (day.pairs?.length ?? 0), 0);
}

export const EXAMS_PATH = "/schedule/exams/group";

/**
 * Session schedule of a group: `[{ id, date, subject, subjectShort, lecturerName, lecturer, room, type, … }]`.
 * Never throws: the result says what happened and Rust decides the state (404 / empty list → «not
 * published yet»; network error, 401/403, CORS → «failed»). The body is passed on untouched.
 */
export async function fetchExamsRaw(groupId: number): Promise<ExamsFetch> {
  const url = `${API}${EXAMS_PATH}?groupId=${encodeURIComponent(groupId)}`;
  const base = { groupId, httpStatus: null, body: null, error: null };
  const sim = await simulation().catch(() => null);
  if (sim) return { ...base, kind: "ok", httpStatus: 200, body: JSON.stringify(sim.exams ?? []) };
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), TIMEOUT_MS);
  try {
    const res = await fetch(url, { signal: ctrl.signal, headers: { Accept: "application/json" } });
    const body = await res.text().catch(() => "");
    const common = { ...base, httpStatus: res.status, body };
    if (res.ok) return { ...common, kind: "ok" };
    if (res.status === 404) return { ...common, kind: "not_found" };
    return { ...common, kind: "failed", error: `HTTP ${res.status}` };
  } catch (e) {
    // A blocked cross-origin request and a lost connection look the same to fetch().
    const aborted = (e as Error).name === "AbortError";
    return { ...base, kind: "failed", error: aborted ? "timeout" : `network/CORS: ${(e as Error).message}` };
  } finally {
    clearTimeout(timer);
  }
}
