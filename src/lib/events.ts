/** Tiny app-wide signals between independent parts of the UI. */
function signal(name: string) {
  const type = `kpihub:${name}`;
  return {
    emit: () => window.dispatchEvent(new Event(type)),
    on: (fn: () => void): (() => void) => {
      window.addEventListener(type, fn);
      return () => window.removeEventListener(type, fn);
    },
  };
}

export const profileChanged = signal("profile-changed");
export const scheduleChanged = signal("schedule-changed");
/** Grading rules or scored works changed. */
export const gradingChanged = signal("grading-changed");
export const examsChanged = signal("exams-changed");
export const tourRequested = signal("tour-requested");
/** «Почати новий семестр» in «Налаштування». */
export const semesterRequested = signal("semester-requested");

/** Opens the window of overlapping disciplines: the undecided ones, or all of them to choose again. */
export const electivesRequested = {
  emit: (mode: "pending" | "all") => window.dispatchEvent(new CustomEvent("kpihub:electives", { detail: mode })),
  on: (fn: (mode: "pending" | "all") => void): (() => void) => {
    const h = (e: Event) => fn((e as CustomEvent).detail);
    window.addEventListener("kpihub:electives", h);
    return () => window.removeEventListener("kpihub:electives", h);
  },
};

/** Page mini-tour of a subject asks the page to show a tab. */
export const tourSubjectTab = {
  emit: (tab: "assignments" | "grading" | "materials") => window.dispatchEvent(new CustomEvent("kpihub:tour-subject-tab", { detail: tab })),
  on: (fn: (tab: "assignments" | "grading" | "materials") => void): (() => void) => {
    const h = (e: Event) => fn((e as CustomEvent).detail);
    window.addEventListener("kpihub:tour-subject-tab", h);
    return () => window.removeEventListener("kpihub:tour-subject-tab", h);
  },
};
