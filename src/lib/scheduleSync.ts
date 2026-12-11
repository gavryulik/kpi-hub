import { toast } from "sonner";
import { formatCount, t } from "@/i18n/uk";
import { api } from "./api";
import { scheduleChanged } from "./events";
import { ensureExams, refreshExams } from "./examsSync";
import { fetchCurrentWeek, fetchGroups, fetchLessonsRaw, ScheduleError } from "./kpiApi";
import type { ImportReport, KpiGroup, ScheduleView } from "./types";

const DAY_MS = 24 * 3_600_000;

/** Downloads the group list once (or on demand). Returns false if it is unavailable. */
export async function ensureGroups(force = false): Promise<boolean> {
  if (!force && (await api.groupsCount()) > 0) return true;
  try {
    await api.saveGroups(await fetchGroups());
    return true;
  } catch {
    return (await api.groupsCount()) > 0;
  }
}

/** Fills profile.groupId from the typed group name, if it matches the KPI list. */
async function resolveProfileGroup(): Promise<KpiGroup | null> {
  const p = await api.getProfile();
  if (p.groupId) return { id: p.groupId, name: p.group, faculty: "" };
  if (!p.group.trim() || !(await ensureGroups())) return null;
  const g = await api.findGroup(p.group);
  if (!g) throw new ScheduleError(t("schedule.errors.groupNotFound", { name: p.group }));
  await api.setProfile({ ...p, group: g.name, groupId: g.id });
  return g;
}

export function isStale(view: ScheduleView, groupId: number, now = Date.now()): boolean {
  const { fetchedAt, groupId: cachedGroup } = view.meta;
  return cachedGroup !== groupId || !fetchedAt || now - Date.parse(fetchedAt) > DAY_MS;
}

/**
 * Tells the user what the subject import did. Automatic runs only speak up when something was
 * added; a manual run always answers.
 */
export function reportImport(r: ImportReport, manual: boolean) {
  if (r.created > 0) toast.success(t("schedule.import.added", { count: formatCount(r.created, "newSubjects") }));
  else if (manual && r.linked === 0 && r.updated === 0) toast.info(t("schedule.import.none"));
  if (manual && r.linked > 0) toast.info(t("schedule.import.linked", { count: r.linked }));
  if (manual && r.updated > 0) toast.info(t("schedule.import.updated", { count: r.updated }));
  if (manual && r.skippedIgnored > 0) toast.info(t("schedule.import.skipped", { count: r.skippedIgnored }));
}

let inflight: Promise<ScheduleView> | null = null;

/**
 * Downloads the schedule if the cache is older than a day, belongs to another group, or `force`.
 * On failure the cached schedule is kept and a ScheduleError with a Ukrainian message is thrown.
 *
 * `manual` is for refreshes the user asked for with the «Оновити розклад» button: besides new
 * disciplines it also restores subjects deleted earlier. Background refreshes (startup, hourly
 * timer) and the refresh after a group change leave deleted subjects deleted.
 */
/**
 * Runs a schedule-changing job (e.g. switching the group) alone: waits for a running refresh and
 * makes refreshes started meanwhile share this job's result instead of racing it.
 */
export async function exclusiveSchedule<T>(job: () => Promise<T>): Promise<T> {
  if (inflight) await inflight.catch(() => {});
  const run = job();
  // a background refresh that waits on this one gets the schedule as it is afterwards
  const tracked = run.then(() => api.getSchedule());
  tracked.catch(() => {});
  inflight = tracked;
  try {
    return await run;
  } finally {
    if (inflight === tracked) inflight = null;
  }
}

export async function refreshSchedule(force = false, manual = false): Promise<ScheduleView> {
  if (inflight) {
    if (!manual) return inflight;
    // Don't let the user's click be swallowed by a background refresh that is already running.
    await inflight.catch(() => {});
  }
  const run = (async () => {
    const group = await resolveProfileGroup();
    if (!group) throw new ScheduleError(t("schedule.errors.noGroup"));
    const cached = await api.getSchedule();
    if (!force && !isStale(cached, group.id)) {
      void ensureExams(group.id);
      return cached;
    }

    const [{ raw, pairs }, week] = await Promise.all([fetchLessonsRaw(group.id), fetchCurrentWeek()]);
    const hadLessons = cached.meta.groupId === group.id && cached.kpiLessons > 0;
    if (pairs === 0 && hadLessons) {
      throw new ScheduleError(t("schedule.errors.emptyKeptOld", { name: group.name }));
    }
    const view = await api.saveSchedule(group.id, group.name, raw, week, manual);
    scheduleChanged.emit();
    void refreshExams(group.id); // separate and silent: a failure here never affects the lessons
    if (view.import) reportImport(view.import, false); // «Додано N нових предметів з розкладу»
    return view;
  })();
  inflight = run;
  try {
    return await run;
  } finally {
    if (inflight === run) inflight = null;
  }
}
