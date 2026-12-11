import { AlarmClock, CalendarClock } from "lucide-react";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { t } from "@/i18n/uk";
import { formatDateTime, formatShortDue, formatTimeLeft, urgency } from "@/lib/date";
import { cn } from "@/lib/utils";

const tone = {
  overdue: "bg-destructive/12 text-destructive",
  soon: "bg-warning/12 text-warning",
  later: "text-muted-foreground",
};

/** Urgent deadlines show time left; later ones show the date. Exact date in the tooltip. */
export default function DueChip({ dueAt, now, done }: { dueAt: string; now: number; done?: boolean }) {
  const u = done ? "later" : urgency(dueAt, now);
  const text =
    u === "overdue" ? t("time.overdue")
    : u === "soon" ? `${t("time.left")} ${formatTimeLeft(Date.parse(dueAt) - now)}`
    : formatShortDue(dueAt);
  const Icon = u === "later" ? CalendarClock : AlarmClock;
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span className={cn("inline-flex h-6 items-center gap-1.5 rounded-md px-2 text-xs font-medium tabular-nums whitespace-nowrap", tone[u])}>
          <Icon className="size-3.5" />
          {text}
        </span>
      </TooltipTrigger>
      <TooltipContent>{formatDateTime(dueAt)}</TooltipContent>
    </Tooltip>
  );
}
