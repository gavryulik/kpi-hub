import { driver, type DriveStep } from "driver.js";
import "driver.js/dist/driver.css";
import { t } from "@/i18n/uk";
import { api } from "./api";
import { tourSubjectTab } from "./events";
import {
  availableSteps, effectiveTabs, finishMain, finishPage, isShownInDom, MAIN_STEPS, PAGE_STEPS,
  type SubjectTab, type TourPage, type TourState, type TourStep,
} from "./tour";

let active = false;

export const tourIsActive = () => active;

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Opens a subject tab and waits (briefly) until the element of the next step is there. */
async function openTab(tab: SubjectTab, selector: string) {
  tourSubjectTab.emit(tab);
  for (let i = 0; i < 30 && !isShownInDom(selector); i++) await sleep(50);
}

/** Runs the steps whose elements exist. Returns false (and shows nothing) when none do or anything fails. */
function run(shown: TourStep[], onEnd: () => void): boolean {
  if (active || shown.length === 0) return false;
  try {
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    // Subject page: moving between steps that live in different tabs opens the right tab first.
    const tabs = shown.some((s) => s.tab) ? effectiveTabs(shown) : null;
    const drive: DriveStep[] = shown.map((s, i) => {
      const popover: DriveStep["popover"] = { title: t(s.title), description: t(s.text), side: s.side, align: "start" };
      if (tabs && i < shown.length - 1 && tabs[i + 1] !== tabs[i]) {
        popover.onNextClick = (_el, _step, { driver: dr }) => {
          void openTab(tabs[i + 1], shown[i + 1].selector).then(() => dr.moveNext());
        };
      }
      if (tabs && i > 0 && tabs[i - 1] !== tabs[i]) {
        popover.onPrevClick = (_el, _step, { driver: dr }) => {
          void openTab(tabs[i - 1], shown[i - 1].selector).then(() => dr.movePrevious());
        };
      }
      return { element: s.selector, popover };
    });
    const d = driver({
      steps: drive,
      animate: !reduce,
      smoothScroll: !reduce,
      overlayOpacity: 0.55,
      stagePadding: 6,
      stageRadius: 8,
      popoverOffset: 12,
      popoverClass: "kpi-tour",
      allowClose: true,
      allowKeyboardControl: true,
      showButtons: ["previous", "next"],
      showProgress: true,
      progressText: t("tour.progress").replace("{current}", "{{current}}").replace("{total}", "{{total}}"),
      nextBtnText: t("tour.next"),
      prevBtnText: t("tour.prev"),
      doneBtnText: t("tour.done"),
      closeBtnLabel: t("common.close"),
      onPopoverRender: (popover, { driver: dr }) => {
        if (dr.isLastStep()) return;
        const skip = document.createElement("button");
        skip.type = "button";
        skip.textContent = t("tour.skip");
        skip.className = "kpi-tour-skip";
        skip.addEventListener("click", () => dr.destroy());
        popover.footerButtons.prepend(skip);
      },
      onDestroyed: () => {
        active = false;
        if (shown.some((s) => s.tab)) tourSubjectTab.emit("assignments");
        onEnd();
      },
    });
    active = true;
    d.drive();
    return true;
  } catch (e) {
    console.error("tour failed", e);
    active = false;
    return false;
  }
}

async function mark(update: (s: TourState) => TourState) {
  try {
    await api.setTourState(update(await api.getTourState()));
  } catch (e) {
    console.error("tour state not saved", e);
  }
}

/** The main tour; ending it in any way (last step, «Пропустити», Esc) counts as done. */
export function startMainTour(): boolean {
  return run(availableSteps(MAIN_STEPS, (s) => isShownInDom(s.selector)), () => void mark(finishMain));
}

/**
 * The mini-tour of a page. It looks at no flag (the automatic start checks them in `usePageTour`), so the «?» button can use it as is.
 * Shows nothing and marks nothing when no step has its element on the screen.
 */
export async function startPageTour(page: TourPage): Promise<boolean> {
  if (active) return false;
  try {
    if (page === "subject") {
      // Start from the first tab so that «does the works list have rows» is decided on a known screen.
      tourSubjectTab.emit("assignments");
      await sleep(150);
    }
    const steps = availableSteps(PAGE_STEPS[page], (s) =>
      s.tab && s.tab !== "assignments" ? isShownInDom(`[data-tour="tab-${s.tab}"]`) : isShownInDom(s.selector),
    );
    return run(steps, () => void mark((st) => finishPage(st, page)));
  } catch (e) {
    console.error("page tour failed", e);
    return false;
  }
}
