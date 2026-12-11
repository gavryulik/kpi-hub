import { CalendarX2, CloudOff, RefreshCw, TriangleAlert } from "lucide-react";
import { useState } from "react";
import EmptyState from "@/components/app/EmptyState";
import ExamRow from "@/components/app/ExamRow";
import UnboundDisciplines from "@/components/app/UnboundDisciplines";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n/uk";
import { formatShortDay } from "@/lib/date";
import { groupExamsByDate, unboundExamDisciplines } from "@/lib/exams";
import { refreshExams } from "@/lib/examsSync";
import type { ExamsView } from "@/lib/types";
import { cn } from "@/lib/utils";

/** «Розклад сесії»: exams and credits by date, with the empty / failed states. */
export default function SessionView({ view, groupId }: { view: ExamsView | null; groupId: number | null }) {
  const [busy, setBusy] = useState(false);
  if (!view) return null;

  async function retry() {
    if (!groupId) return;
    setBusy(true);
    await refreshExams(groupId);
    setBusy(false);
  }
  const retryButton = groupId ? (
    <Button variant="outline" onClick={retry} disabled={busy}>
      <RefreshCw className={cn(busy && "animate-spin")} /> {t("session.retry")}
    </Button>
  ) : null;
  if (view.exams.length === 0) {
    const failed = view.meta.state === "failed";
    return (
      <div>
        <EmptyState
          icon={failed ? CloudOff : CalendarX2}
          title={failed ? t("session.failedTitle") : t("session.emptyTitle")}
          text={failed ? t("session.failedText") : t("session.emptyText")}
          action={failed ? retryButton : undefined}
        />
      </div>
    );
  }

  const days = groupExamsByDate(view.exams);
  return (
    <div>
      {view.meta.error && (
        <div className="mb-5 flex flex-wrap items-center gap-3 rounded-xl border border-dashed px-4 py-3 text-sm">
          <TriangleAlert className="size-4 text-warning" />
          <span className="mr-auto text-muted-foreground">{t("session.failedBanner")}</span>
          {retryButton}
        </div>
      )}
      <UnboundDisciplines names={unboundExamDisciplines(view.exams)} />
      <div className="space-y-6">
        {days.map(({ date, items }) => (
          <section key={date ?? "unknown"}>
            <h2 className="mb-2 text-[13px] font-medium capitalize text-muted-foreground">
              {items[0].startsAt ? formatShortDay(items[0].startsAt) : t("session.dateUnknown")}
            </h2>
            <div className="divide-y overflow-hidden rounded-xl border bg-card">
              {items.map((e) => <ExamRow key={e.id} exam={e} highlight={e.id === view.nextId} />)}
            </div>
          </section>
        ))}
      </div>
    </div>
  );
}
