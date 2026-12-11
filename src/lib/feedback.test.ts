import { describe, expect, it } from "vitest";
import * as defaults from "@/config/feedback";
import { feedbackChannel, feedbackUrl, httpsUrl, type FeedbackConfig } from "./feedback";

const all: FeedbackConfig = {
  form: "https://forms.example/abc",
  telegram: "https://t.me/example",
  email: "dev@example.com",
  issues: "https://github.com/someone/app/issues",
};
const appLine = "Версія 1.0.0, macOS (aarch64)";

describe("feedback channel", () => {
  it("takes the first filled one: form, Telegram, email, issues", () => {
    expect(feedbackChannel(all)?.kind).toBe("form");
    expect(feedbackChannel({ ...all, form: "" })?.kind).toBe("telegram");
    expect(feedbackChannel({ ...all, form: "", telegram: "  " })?.kind).toBe("email");
    expect(feedbackChannel({ ...all, form: "", telegram: "", email: "" })?.kind).toBe("issues");
    expect(feedbackChannel({ form: "", telegram: "", email: "", issues: "" })).toBeNull();
  });
  it("skips values that are not an address", () => {
    expect(feedbackChannel({ form: "javascript:alert(1)", telegram: "t.me/x", email: "not an email", issues: "" })).toBeNull();
    expect(httpsUrl("http://example.com")).toBeNull();
    expect(httpsUrl("")).toBeNull();
    expect(httpsUrl(" https://example.com/x ")).toBe("https://example.com/x");
  });
  it("out of the box the form wins over the issue tracker, and both buttons open it", () => {
    expect([defaults.FEEDBACK_TELEGRAM_URL, defaults.FEEDBACK_EMAIL]).toEqual(["", ""]);
    expect(httpsUrl(defaults.REPO_URL)).toBe(defaults.REPO_URL);
    const channel = feedbackChannel({ form: defaults.FEEDBACK_FORM_URL, telegram: "", email: "", issues: defaults.ISSUES_URL })!;
    expect(channel.kind).toBe("form");
    expect(feedbackUrl(channel, "bug", appLine)).toBe("https://forms.gle/rGcJa4pyEPtxs1JD8");
    expect(feedbackUrl(channel, "idea", appLine)).toBe("https://forms.gle/rGcJa4pyEPtxs1JD8");
  });
});

describe("what gets opened", () => {
  it("a form and Telegram as they are", () => {
    expect(feedbackUrl(feedbackChannel(all)!, "bug", appLine)).toBe(all.form);
  });
  it("an email with a subject and a template", () => {
    const url = feedbackUrl({ kind: "email", target: all.email }, "bug", appLine);
    expect(url.startsWith("mailto:dev@example.com?subject=")).toBe(true);
    expect(url).not.toContain("+"); // spaces are %20, or mail programs show pluses
    const text = decodeURIComponent(url);
    expect(text).toContain("КПІ Хаб: помилка");
    expect(text).toContain("Що сталося");
    expect(text).toContain(appLine);
  });
  it("a new issue with the same", () => {
    const url = feedbackUrl({ kind: "issues", target: all.issues }, "idea", appLine);
    expect(url.startsWith("https://github.com/someone/app/issues/new?title=")).toBe(true);
    expect(decodeURIComponent(url)).toContain("пропозиція");
    expect(decodeURIComponent(url)).toContain(appLine);
  });
});
