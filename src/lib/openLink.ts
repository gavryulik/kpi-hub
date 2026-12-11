import { openUrl } from "@tauri-apps/plugin-opener";
import { toast } from "sonner";
import { t } from "@/i18n/uk";
import { isValidUrl } from "./schedule";

/** Opens a class link in the user's browser. */
export async function openLink(url: string) {
  if (!isValidUrl(url)) return toast.error(t("schedule.urlInvalid"));
  try {
    await openUrl(url);
  } catch (e) {
    console.error("openUrl failed", e);
    toast.error(t("common.actionFailed"));
  }
}
