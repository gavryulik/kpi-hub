import { useEffect, useState } from "react";
import { api } from "./api";
import { scheduleChanged } from "./events";
import type { Electives } from "./types";

/** Overlapping and hidden disciplines; reloaded when the schedule changes. */
export function useElectives(): Electives | null {
  const [data, setData] = useState<Electives | null>(null);
  useEffect(() => {
    let live = true;
    const load = () => api.getElectives().then((d) => live && setData(d)).catch((e) => console.warn("electives:", e));
    load();
    const off = scheduleChanged.on(load);
    return () => { live = false; off(); };
  }, []);
  return data;
}
