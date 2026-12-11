import { openUrl } from "@tauri-apps/plugin-opener";
import { Bug, ExternalLink, Heart, Lightbulb, MessageSquare, type LucideIcon } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { toast } from "sonner";
import pkg from "../../package.json";
import appIcon from "@/assets/app-icon.svg";
import PageHeader from "@/components/app/PageHeader";
import { Button } from "@/components/ui/button";
import { FEEDBACK_EMAIL, FEEDBACK_FORM_URL, FEEDBACK_TELEGRAM_URL, ISSUES_URL, REPO_URL } from "@/config/feedback";
import { SUPPORT_JAR_URL } from "@/config/support";
import { t } from "@/i18n/uk";
import { api } from "@/lib/api";
import { feedbackChannel, feedbackUrl, httpsUrl, type FeedbackType } from "@/lib/feedback";
import { jarUrl } from "@/lib/support";
import type { AppInfo } from "@/lib/types";

function Card({ icon: Icon, title, children }: { icon: LucideIcon; title: string; children: ReactNode }) {
  return (
    <section className="grid gap-3 rounded-xl border bg-card p-5">
      <h2 className="flex items-center gap-2 text-base font-semibold">
        <Icon className="size-4.5 text-brand" /> {title}
      </h2>
      {children}
    </section>
  );
}

/** «Про застосунок»: the app, feedback and the optional «Підтримати автора». */
export default function About() {
  const jar = jarUrl(SUPPORT_JAR_URL);
  const channel = feedbackChannel({ form: FEEDBACK_FORM_URL, telegram: FEEDBACK_TELEGRAM_URL, email: FEEDBACK_EMAIL, issues: ISSUES_URL });
  const repo = httpsUrl(REPO_URL);
  const [info, setInfo] = useState<AppInfo | null>(null);

  useEffect(() => { api.appInfo().then(setInfo).catch(() => setInfo(null)); }, []);

  async function open(url: string) {
    try { await openUrl(url); } catch (e) { console.error("openUrl failed", e); toast.error(t("common.actionFailed")); }
  }
  const send = (type: FeedbackType) =>
    open(feedbackUrl(channel!, type, t("feedback.appLine", { version: info?.version ?? pkg.version, os: info?.os ?? "?", arch: info?.arch ?? "?" })));

  return (
    <div>
      <PageHeader title={t("about.title")} />
      <div className="grid gap-4">
        <div className="flex items-center gap-4 pb-2">
          <img src={appIcon} alt="" className="size-14 shrink-0 rounded-xl dark:ring-1 dark:ring-border" draggable={false} />
          <div className="min-w-0">
            <p className="text-lg font-semibold tracking-tight">{t("about.name")}</p>
            <p className="text-sm text-muted-foreground">{t("about.unofficial")}</p>
            {repo && (
              <Button variant="outline" size="sm" className="mt-2" onClick={() => open(repo)}>
                <ExternalLink /> {t("about.repo")}
              </Button>
            )}
          </div>
        </div>

        <Card icon={MessageSquare} title={t("feedback.title")}>
          {channel ? (
            <>
              <p className="text-sm text-muted-foreground">{t("feedback.text")}</p>
              <div className="flex flex-wrap gap-2">
                <Button onClick={() => send("bug")}><Bug /> {t("feedback.bug")}</Button>
                <Button variant="outline" onClick={() => send("idea")}><Lightbulb /> {t("feedback.idea")}</Button>
              </div>
            </>
          ) : (
            <p className="text-sm text-muted-foreground">{t("feedback.soon")}</p>
          )}
        </Card>

        {jar && (
          <Card icon={Heart} title={t("about.supportTitle")}>
            <p className="text-sm text-muted-foreground">{t("about.supportText")}</p>
            <div>
              <Button onClick={() => open(jar)}><Heart /> {t("about.support")}</Button>
            </div>
          </Card>
        )}
      </div>
    </div>
  );
}
