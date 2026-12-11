import { formatCount, t } from "@/i18n/uk";
import { formatDate } from "./date";
import type { RestoreInfo } from "./types";

const REMIND_AFTER_MS = 30 * 24 * 60 * 60 * 1000;

/** A soft reminder: no copy for more than 30 days, or never. */
export const backupStale = (lastAt: string | null, now: number) => !lastAt || now - Date.parse(lastAt) > REMIND_AFTER_MS;

export const restoreWarning = (info: RestoreInfo) =>
  t("backup.confirmHint", {
    date: formatDate(info.createdAt),
    subjects: formatCount(info.subjects, "subjectsCount"),
    files: formatCount(info.files, "files"),
  });
