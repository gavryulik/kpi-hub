import { subjectFill } from "@/lib/color";
import { useNavigate } from "react-router-dom";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { t } from "@/i18n/uk";
import { formatDateTime, kyivDate, upcomingDays } from "@/lib/date";
import { deadlineParts, joinParts } from "@/lib/deadlines";
import { useSubjects } from "@/lib/subjects";
import type { DeadlineItem } from "@/lib/types";
import { cn } from "@/lib/utils";

const MAX_PER_DAY = 3;

/** Compact label for narrow day columns: "АСД Лаб №3" or the manual title. */
function pillText(d: DeadlineItem, short: string | null): string {
  if (d.source === "manual" || !d.kind) return d.title;
  const kind = t(`assignments.kindsShort.${d.kind}`) + (d.number ? ` №${d.number}` : "");
  return short ? `${short} ${kind}` : kind;
}

/** Next 7 days with deadlines as pills colored by subject. */
export default function WeekStrip({ items, now }: { items: DeadlineItem[]; now: number }) {
  const { byId } = useSubjects();
  const navigate = useNavigate();
  const days = upcomingDays(now, 7);

  return (
    <div className="grid grid-cols-7 gap-px overflow-hidden rounded-xl border bg-border">
      {days.map((day) => {
        const due = items.filter((d) => kyivDate(d.dueAt) === day.date);
        return (
          <div key={day.date} className={cn("flex min-h-28 flex-col gap-1.5 bg-card p-2", day.isToday && "bg-[color-mix(in_oklab,var(--primary)_7%,var(--card))]")}>
            <div className="flex items-center justify-between px-0.5">
              <span className={cn("text-xs", day.isToday ? "font-medium text-brand" : "text-muted-foreground")}>{day.weekday}</span>
              <span
                className={cn(
                  "grid size-6 place-items-center rounded-full text-xs font-medium tabular-nums",
                  day.isToday && "bg-primary text-primary-foreground",
                )}
              >
                {day.day}
              </span>
            </div>
            {due.slice(0, MAX_PER_DAY).map((d) => {
              const subject = byId(d.subjectId);
              const parts = deadlineParts(d);
              return (
                <Tooltip key={`${d.source}-${d.id}`}>
                  <TooltipTrigger asChild>
                    <button
                      type="button"
                      onClick={() => navigate(subject ? `/subjects/${subject.id}` : "/tasks?mode=dated")}
                      className="truncate rounded-[5px] border-l-2 px-1.5 py-0.5 text-left text-[11px] leading-4 font-medium outline-none hover:brightness-95 focus-visible:ring-2 focus-visible:ring-ring dark:hover:brightness-125"
                      style={{
                        borderColor: subject ? subjectFill(subject.color) : "var(--muted-foreground)",
                        background: `color-mix(in oklch, ${subject?.color ?? "var(--muted-foreground)"} 14%, transparent)`,
                      }}
                    >
                      {pillText(d, subject?.shortName ?? null)}
                    </button>
                  </TooltipTrigger>
                  <TooltipContent>
                    {joinParts(parts)}
                    <div className="opacity-70">{formatDateTime(d.dueAt)}</div>
                  </TooltipContent>
                </Tooltip>
              );
            })}
            {due.length > MAX_PER_DAY && (
              <span className="px-1 text-[11px] text-muted-foreground">{t("today.more", { n: due.length - MAX_PER_DAY })}</span>
            )}
          </div>
        );
      })}
    </div>
  );
}
