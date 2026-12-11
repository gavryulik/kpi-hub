// WebKit's own validation bubble is in English («Invalid value»): date and time fields say it in Ukrainian.
import { t } from "@/i18n/uk";

/** The text for an invalid `type="date" | "time"` input; "" leaves the browser's own. */
export function dateValidityMessage(type: string | undefined, v: ValidityState): string {
  if (type !== "date" && type !== "time") return "";
  if (v.badInput || v.valueMissing) return t(type === "date" ? "common.fullDate" : "common.fullTime");
  if (v.rangeOverflow || v.rangeUnderflow) return t("common.dateOutOfRange");
  return "";
}

/**
 * Handlers for such an input. The custom text is set when the bubble is about to show and dropped on the
 * next touch of the field: left in place it would keep a corrected (or emptied) field invalid.
 */
export function dateValidityProps(type: string | undefined, own: React.ComponentProps<"input">): React.ComponentProps<"input"> {
  if (type !== "date" && type !== "time") return {};
  const clear = (el: HTMLInputElement) => el.setCustomValidity("");
  return {
    onInvalid: (e) => { own.onInvalid?.(e); const el = e.currentTarget; clear(el); el.setCustomValidity(dateValidityMessage(type, el.validity)); },
    onKeyDown: (e) => { clear(e.currentTarget); own.onKeyDown?.(e); },
    onInput: (e) => { clear(e.currentTarget); own.onInput?.(e); },
    onBlur: (e) => { clear(e.currentTarget); own.onBlur?.(e); },
  };
}
