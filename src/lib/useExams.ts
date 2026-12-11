import { useCallback, useEffect, useState } from "react";
import { api } from "./api";
import { examsChanged, scheduleChanged } from "./events";
import type { ExamsView } from "./types";

/** The session schedule; reloads when it or the class schedule (subject bindings) changes. */
export function useExams() {
  const [view, setView] = useState<ExamsView | null>(null);
  const load = useCallback(() => {
    api.getExams().then(setView).catch((e) => console.error("exams load failed", e));
  }, []);
  useEffect(() => {
    load();
    const off = [examsChanged.on(load), scheduleChanged.on(load)];
    // «через N днів» and «upcoming» are computed on load; refresh now and then.
    const timer = setInterval(load, 5 * 60_000);
    return () => { off.forEach((f) => f()); clearInterval(timer); };
  }, [load]);
  return view;
}
