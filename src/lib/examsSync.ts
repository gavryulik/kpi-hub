import { api } from "./api";
import { examsChanged } from "./events";
import { fetchExamsRaw } from "./kpiApi";
import type { ExamsView } from "./types";

let inflight: Promise<ExamsView | null> | null = null;

/**
 * Downloads the session schedule and hands it to Rust. Never throws and never touches the class
 * schedule: any problem ends up as the «не вдалося завантажити» state of the session view.
 */
export function refreshExams(groupId: number): Promise<ExamsView | null> {
  if (inflight) return inflight;
  const run = (async () => {
    try {
      const view = await api.saveExams(await fetchExamsRaw(groupId));
      examsChanged.emit();
      return view;
    } catch (e) {
      console.error("exams refresh failed", e);
      return null;
    }
  })();
  inflight = run;
  void run.finally(() => { if (inflight === run) inflight = null; });
  return run;
}

/** Fetch the session too when it was never fetched (or for another group) even if the lessons cache is fresh. */
export async function ensureExams(groupId: number): Promise<void> {
  try {
    const v = await api.getExams();
    if (v.meta.state === "never" || v.meta.groupId !== groupId) await refreshExams(groupId);
  } catch (e) {
    console.error("exams check failed", e);
  }
}
