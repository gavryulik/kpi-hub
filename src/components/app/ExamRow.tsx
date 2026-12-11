import { subjectFill } from "@/lib/color";
import { MapPin, UserRound } from "lucide-react";
import { t } from "@/i18n/uk";
import { countdown, examDay, examTime, examTitle, examWhen, eventLabel } from "@/lib/exams";
import { useSubjects } from "@/lib/subjects";
import type { Exam } from "@/lib/types";
import { cn } from "@/lib/utils";

const KIND_STYLE = {
  exam: "bg-destructive/12 text-destructive",
  credit: "bg-success/12 text-success",
  consultation: "bg-info/12 text-info",
  unknown: "bg-warning/12 text-warning",
} as const;

/**
 * One exam in the session list. A cancelled one is struck through; a changed one says what it was.
 * `withDate`: the row is not under a day heading (the subject page), so it shows the day too.
 */
export default function ExamRow({ exam: e, highlight, withDate }: { exam: Exam; highlight?: boolean; withDate?: boolean }) {
  const { byId } = useSubjects();
  const subject = byId(e.subjectId);
  const cancelled = e.status === "cancelled";
  const was = [
    e.prevStartsAt && e.prevStartsAt !== e.startsAt ? t("session.wasWhen", { when: examWhen({ ...e, startsAt: e.prevStartsAt }) }) : "",
    e.prevRoom && e.prevRoom !== e.room ? t("session.wasRoom", { room: e.prevRoom }) : "",
  ].filter(Boolean).join(", ");

  return (
    <div className={cn("relative flex min-h-14 items-center gap-3 py-2 pl-4 pr-3", highlight && "bg-primary/[0.06]")}>
      {subject && <span className="absolute inset-y-2 left-0 w-[3px] rounded-r-full" style={{ background: subjectFill(subject.color) }} />}
      {withDate ? (
        <span className="w-[4.75rem] shrink-0 text-[13px] leading-tight tabular-nums text-muted-foreground">
          <span className="block">{examDay(e)}</span>
          {examTime(e) && <span className="block text-xs">{examTime(e)}</span>}
        </span>
      ) : (
        <span className="w-12 shrink-0 text-[13px] tabular-nums text-muted-foreground">{examTime(e) || "-"}</span>
      )}
      <span className={cn("inline-flex h-5 shrink-0 items-center rounded-md px-2 text-[11px] font-medium", cancelled ? "bg-muted text-muted-foreground" : KIND_STYLE[e.kind])}>
        {eventLabel(e)}
      </span>
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-2">
          <span title={examTitle(e, subject)} className={cn("truncate text-[13.5px] font-medium", cancelled && "text-muted-foreground line-through")}>
            {examTitle(e, subject)}
          </span>
          {e.retake && e.kind !== "unknown" && (
            <span className="shrink-0 rounded-md bg-warning/12 px-1.5 py-0.5 text-[10.5px] font-semibold text-warning">
              {t("session.retake")}
            </span>
          )}
          {e.changed && (
            <span className="shrink-0 rounded-md bg-warning/12 px-1.5 py-0.5 text-[10.5px] font-semibold text-warning">
              {cancelled ? t("session.cancelled") : t("session.changed")}
            </span>
          )}
          {!subject && <span className="shrink-0 text-[11px] text-muted-foreground">{t("session.noSubject")}</span>}
        </span>
        <span className="flex flex-wrap items-center gap-x-3 text-xs text-muted-foreground">
          {e.lecturer && (
            <span title={e.lecturer} className="inline-flex min-w-0 items-center gap-1">
              <UserRound className="size-3 shrink-0" /><span className="truncate">{e.lecturer}</span>
            </span>
          )}
          {was && <span>{was}</span>}
        </span>
      </span>
      {e.room && (
        <span className="inline-flex shrink-0 items-center gap-1 text-xs text-muted-foreground">
          <MapPin className="size-3.5" /> {e.room}
        </span>
      )}
      {e.upcoming && e.daysLeft !== null && (
        <span className="w-24 shrink-0 text-right text-xs text-muted-foreground">{countdown(e.daysLeft)}</span>
      )}
    </div>
  );
}
