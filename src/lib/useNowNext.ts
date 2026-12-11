import { useEffect, useState } from "react";
import { api } from "./api";
import { scheduleChanged } from "./events";
import type { DayPlan, NowNext } from "./types";

/** Current/next class and today's classes; refreshed with `now` and on schedule changes. */
export function useNowNext(now: number): NowNext | null {
  const [data, setData] = useState<NowNext | null>(null);
  const [tick, setTick] = useState(0);
  useEffect(() => scheduleChanged.on(() => setTick((x) => x + 1)), []);
  useEffect(() => {
    let live = true;
    api.getNowNext().then((d) => live && setData(d)).catch((e) => console.warn("now/next:", e));
    return () => { live = false; };
  }, [now, tick]);
  return data;
}

/** What «Сьогодні» shows for classes; refreshed with `now` and on schedule changes. */
export function useDayPlan(now: number): DayPlan | null {
  const [data, setData] = useState<DayPlan | null>(null);
  const [tick, setTick] = useState(0);
  useEffect(() => scheduleChanged.on(() => setTick((x) => x + 1)), []);
  useEffect(() => {
    let live = true;
    api.getDayPlan().then((d) => live && setData(d)).catch((e) => console.warn("day plan:", e));
    return () => { live = false; };
  }, [now, tick]);
  return data;
}
