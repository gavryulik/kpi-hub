import { t } from "@/i18n/uk";
import type { TasksMode, TasksView } from "./types";

export const TASK_MODES: TasksMode[] = ["all", "week", "dated", "undated"];
export const TASK_VIEWS: TasksView[] = ["subjects", "date"];

/** Addresses of pages that «Завдання» took over, with the filter that shows what they showed. */
export const LEGACY_ROUTES = [{ from: "/deadlines", to: "/tasks?mode=dated" }];

/** `?mode=` of the page address. */
export const modeFromParam = (value: string | null): TasksMode => TASK_MODES.find((m) => m === value) ?? "all";

/** The text of an empty list. `total`: works and manual deadlines in the whole app. */
export const tasksEmpty = (mode: TasksMode, total: number, finished = false): string =>
  total === 0 ? t("tasks.nothingYet") : finished ? t("tasks.emptyDone") : t(`tasks.empty.${mode}`);
