// Where feedback goes. Empty values are skipped; with all of them empty the block only says that
// a form is coming. Everything written here is public once the app is shared.
// Priority of the two buttons: form → Telegram → email → issues (see src/lib/feedback.ts).

/** A web form (https://). */
export const FEEDBACK_FORM_URL = "https://forms.gle/rGcJa4pyEPtxs1JD8";
/** A Telegram chat, channel or bot (https://t.me/…). */
export const FEEDBACK_TELEGRAM_URL = "";
export const FEEDBACK_EMAIL = "";
/** The public repository (https://): shown as a link in «Про застосунок». */
export const REPO_URL = "https://github.com/gavryulik/kpi-hub";
/** The issue tracker (https://…/issues). */
export const ISSUES_URL = "https://github.com/gavryulik/kpi-hub/issues";
