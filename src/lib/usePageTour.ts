import { useEffect } from "react";
import { api } from "./api";
import { shouldStartPage, type TourPage } from "./tour";
import { startPageTour, tourIsActive } from "./tourRunner";

/**
 * The first visit to a page shows its mini-tour once — only after the main tour is done and while no
 * other tour is running. `ready` lets a page wait for its data (e.g. the subject).
 */
export function usePageTour(page: TourPage, ready = true) {
  useEffect(() => {
    if (!ready) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let live = true;
    api.getTourState()
      .then((s) => {
        if (!live || !shouldStartPage(s, page)) return;
        // give the page a moment to load its lists
        timer = setTimeout(() => {
          // not over an open window (e.g. the choice of disciplines)
          if (!tourIsActive() && !document.querySelector('[role="dialog"]')) void startPageTour(page);
        }, 900);
      })
      .catch((e) => console.error("tour state unavailable", e));
    return () => { live = false; clearTimeout(timer); };
  }, [page, ready]);
}
