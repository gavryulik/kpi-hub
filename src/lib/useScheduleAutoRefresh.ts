import { useEffect } from "react";
import { refreshSchedule } from "./scheduleSync";

const HOUR_MS = 3_600_000;

/**
 * Keeps the cached schedule fresh: on start and hourly (the WebView stays alive while the
 * window is hidden in the tray). Refreshes only when the cache is older than a day; failures
 * are silent here because the cached copy keeps working — the Schedule page shows its age.
 */
export function useScheduleAutoRefresh(enabled: boolean) {
  useEffect(() => {
    if (!enabled) return;
    const run = () => refreshSchedule(false).catch((e) => console.warn("schedule auto-refresh:", e));
    run();
    const id = setInterval(run, HOUR_MS);
    return () => clearInterval(id);
  }, [enabled]);
}
