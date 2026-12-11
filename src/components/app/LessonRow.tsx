import { subjectFill } from "@/lib/color";
import { Link2, MapPin } from "lucide-react";
import { t } from "@/i18n/uk";
import { openLink } from "@/lib/openLink";
import { isOngoing, isOver, lessonEnd } from "@/lib/schedule";
import { useSubjects } from "@/lib/subjects";
import type { Occurrence } from "@/lib/types";
import { cn } from "@/lib/utils";
import KindPill from "./KindPill";

/** One class in a day list. Click opens the lesson dialog; the link button opens the class link. */
export default function LessonRow({
  occ, now, onOpen, dimPast, highlight, linkLabel,
}: {
  occ: Occurrence;
  now: number;
  onOpen?: () => void;
  dimPast?: boolean;
  /** Marks the nearest class of a day list. */
  highlight?: boolean;
  /** Text of the link button; «онлайн» by default. */
  linkLabel?: string;
}) {
  const { byId } = useSubjects();
  const l = occ.lesson;
  const subject = byId(l.subjectId);
  const ongoing = isOngoing(occ, now);
  const past = dimPast && isOver(occ, now);

  return (
    <div
      data-tour="lesson-row"
      className={cn(
        "relative flex min-h-13 items-center gap-3 py-2 pl-4 pr-3",
        (ongoing || highlight) && "bg-primary/[0.06]",
      )}
    >
      {(subject || ongoing || highlight) && (
        <span
          className={cn("absolute inset-y-2 left-0 w-[3px] rounded-r-full", past && "opacity-40")}
          style={{ background: subject ? subjectFill(subject.color) : "var(--primary)" }}
        />
      )}
      <button type="button" onClick={onOpen} className="flex min-w-0 flex-1 items-center gap-3 text-left outline-none focus-visible:underline">
        <span className="w-[5.5rem] shrink-0 text-[13px] tabular-nums text-muted-foreground">
          {l.start}-{lessonEnd(l.start)}
        </span>
        <KindPill kind={l.kind} className={past ? "bg-muted text-muted-foreground" : undefined} />
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-2">
            <span title={subject?.name ?? l.name} className={cn("truncate text-[13.5px] font-medium", past && "text-muted-foreground")}>
              {subject?.name ?? l.name}
            </span>
            {ongoing && (
              <span className="shrink-0 rounded-md bg-primary px-1.5 py-0.5 text-[10.5px] font-semibold text-primary-foreground">
                {t("schedule.now")}
              </span>
            )}
            {highlight && !ongoing && (
              <span className="shrink-0 rounded-md bg-primary/10 px-1.5 py-0.5 text-[10.5px] font-semibold text-brand">
                {t("today.nearest")}
              </span>
            )}
            {l.source === "manual" && <span className="shrink-0 text-[11px] text-muted-foreground">{t("schedule.manual")}</span>}
          </span>
          <span className="flex items-center gap-3 text-xs text-muted-foreground">
            {l.lecturer && <span title={l.lecturer} className="truncate">{l.lecturer}</span>}
          </span>
        </span>
      </button>
      {l.room && (
        <span className="inline-flex shrink-0 items-center gap-1 text-xs text-muted-foreground">
          <MapPin className="size-3.5" /> {l.room}
        </span>
      )}
      {l.url && (
        <button
          type="button"
          data-tour="lesson-link"
          onClick={() => openLink(l.url!)}
          className="inline-flex h-6 shrink-0 items-center gap-1 rounded-md px-2 text-xs font-medium text-brand outline-none hover:bg-primary/10 focus-visible:ring-2 focus-visible:ring-ring"
        >
          <Link2 className="size-3.5" /> {linkLabel ?? t("schedule.online")}
        </button>
      )}
    </div>
  );
}
