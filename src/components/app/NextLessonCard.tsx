import { Link2, MapPin, UserRound } from "lucide-react";
import { Link } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n/uk";
import { openLink } from "@/lib/openLink";
import { lessonEnd, pairTimer } from "@/lib/schedule";
import { useSubjects } from "@/lib/subjects";
import type { Occurrence } from "@/lib/types";
import { cn } from "@/lib/utils";
import KindPill from "./KindPill";
import SubjectTile from "./SubjectTile";

/** The class happening now, or the next one, with a live countdown. */
export default function NextLessonCard({ occ, ongoing, now }: { occ: Occurrence; ongoing: boolean; now: number }) {
  const { byId } = useSubjects();
  const l = occ.lesson;
  const subject = byId(l.subjectId);

  return (
    <div
      className={cn(
        "relative overflow-hidden rounded-xl border bg-card p-5",
        ongoing && "border-primary/30 bg-primary/[0.04]",
      )}
    >
      <div className="flex items-start gap-4">
        {subject ? (
          <SubjectTile subject={subject} className="size-11 rounded-xl text-sm" />
        ) : (
          <div className="grid size-11 shrink-0 place-items-center rounded-xl bg-muted text-sm font-semibold tabular-nums text-muted-foreground">
            {l.start}
          </div>
        )}
        <div className="min-w-0 flex-1">
          <div className={cn("text-[13px] font-medium", ongoing ? "text-brand" : "text-muted-foreground")}>
            {ongoing ? t("today.currentPair") : t("today.nextPair")}
            <span className="ml-2 font-semibold text-foreground">{pairTimer(occ, ongoing, now)}</span>
          </div>
          <div className="mt-1 truncate text-lg font-semibold tracking-tight">{subject?.name ?? l.name}</div>
          <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1.5 text-[13px] text-muted-foreground">
            <span className="flex items-center gap-2">
              <KindPill kind={l.kind} />
              <span className="tabular-nums">{l.start}-{lessonEnd(l.start)}</span>
            </span>
            {l.room && <span className="flex items-center gap-1"><MapPin className="size-3.5" /> {l.room}</span>}
            {l.lecturer && <span className="flex items-center gap-1"><UserRound className="size-3.5" /> {l.lecturer}</span>}
          </div>
        </div>
        <div className="flex shrink-0 flex-col items-end gap-2">
          {l.url && (
            <Button data-tour="lesson-link" onClick={() => openLink(l.url!)}>
              <Link2 /> {t("schedule.openLink")}
            </Button>
          )}
          <Link to="/schedule" className="text-xs text-muted-foreground hover:text-foreground">{t("today.toSchedule")}</Link>
        </div>
      </div>
    </div>
  );
}
