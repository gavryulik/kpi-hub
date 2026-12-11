import { useEffect } from "react";
import { api } from "@/lib/api";
import { scheduleChanged, tourRequested } from "@/lib/events";
import { shouldStartMain } from "@/lib/tour";
import { startMainTour } from "@/lib/tourRunner";

const MIN_WAIT = 1000;
const MAX_WAIT = 6000;

/** Gives the first schedule download a moment (it creates the subjects), but never longer than MAX_WAIT. */
function settle(): Promise<void> {
  return new Promise((resolve) => {
    const started = Date.now();
    let off = () => {};
    const done = () => { off(); clearTimeout(cap); resolve(); };
    const cap = setTimeout(done, MAX_WAIT);
    off = scheduleChanged.on(() => setTimeout(done, Math.max(0, MIN_WAIT - (Date.now() - started))));
  });
}

/** Starts the main tour once after onboarding, or when «Показати підказки знову» asks for it. Renders nothing. */
export default function TourRunner() {
  useEffect(() => {
    let live = true;
    api.getTourState()
      .then(async (s) => {
        if (!shouldStartMain(s)) return;
        await settle();
        if (live) startMainTour();
      })
      .catch((e) => console.error("tour state unavailable", e));
    const off = tourRequested.on(() => startMainTour());
    return () => { live = false; off(); };
  }, []);
  return null;
}
