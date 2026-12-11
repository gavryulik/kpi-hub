import { t } from "@/i18n/uk";

export interface FeedbackConfig {
  form: string;
  telegram: string;
  email: string;
  issues: string;
}

export type Channel = { kind: "form" | "telegram" | "email" | "issues"; target: string };
export type FeedbackType = "bug" | "idea";

/** The address if it is a usable https one. */
export function httpsUrl(raw: string): string | null {
  const url = raw.trim();
  try {
    return new URL(url).protocol === "https:" ? url : null;
  } catch {
    return null;
  }
}

const emailAddress = (raw: string) => (/^[^\s@?&]+@[^\s@?&]+\.[^\s@?&]+$/.test(raw.trim()) ? raw.trim() : null);

/** The first filled channel, in this order: form, Telegram, email, issues. */
export function feedbackChannel(c: FeedbackConfig): Channel | null {
  const order = [
    ["form", httpsUrl(c.form)],
    ["telegram", httpsUrl(c.telegram)],
    ["email", emailAddress(c.email)],
    ["issues", httpsUrl(c.issues)],
  ] as const;
  const found = order.find(([, target]) => target);
  return found ? { kind: found[0], target: found[1]! } : null;
}

/** An email and an issue get a subject and a template with the version and OS; the rest open as is. */
export function feedbackUrl({ kind, target }: Channel, type: FeedbackType, appLine: string): string {
  const title = t(type === "bug" ? "feedback.bugSubject" : "feedback.ideaSubject");
  const body = `${t(type === "bug" ? "feedback.bugBody" : "feedback.ideaBody")}\n\n---\n${appLine}`;
  const q = encodeURIComponent;
  if (kind === "email") return `mailto:${target}?subject=${q(title)}&body=${q(body)}`;
  if (kind === "issues") {
    const url = new URL(target.replace(/\/issues\/?$/, "/issues/new"));
    return `${url.origin}${url.pathname}?title=${q(title)}&body=${q(body)}`;
  }
  return target;
}
