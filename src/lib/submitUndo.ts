import { toast } from "sonner";
import { t } from "@/i18n/uk";
import { api, errorMessage } from "./api";
import { gradingChanged } from "./events";

/** The safety net against a slip on «Здано»; `false` makes the status final at once. */
export const SUBMIT_UNDO_ENABLED = true;
/** How long the toast stays. Rust allows a little more (src-tauri/src/submit_undo.rs). */
const UNDO_MS = 8000;

/** Call once nothing modal covers the toast (after the points dialog). */
export async function offerSubmitUndo(id: number) {
  if (!SUBMIT_UNDO_ENABLED) return;
  try {
    await api.openSubmitUndo(id);
  } catch (e) {
    toast.error(errorMessage(e));
    return;
  }
  toast(t("assignments.submittedToast"), {
    duration: UNDO_MS,
    action: {
      label: t("common.cancel"),
      onClick: async () => {
        try {
          await api.undoSubmit(id);
          gradingChanged.emit(); // works, grading and subject cards reload
        } catch (e) {
          toast.error(errorMessage(e));
        }
      },
    },
  });
}
