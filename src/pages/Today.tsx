import { CalendarCheck, Flame, Plus } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import DeadlineList from "@/components/app/DeadlineList";
import ElectivesBanner from "@/components/app/ElectivesBanner";
import EmptyState from "@/components/app/EmptyState";
import LessonDialog from "@/components/app/LessonDialog";
import LessonRow from "@/components/app/LessonRow";
import NextExamCard from "@/components/app/NextExamCard";
import NextLessonCard from "@/components/app/NextLessonCard";
import PageHeader from "@/components/app/PageHeader";
import WeekStrip from "@/components/app/WeekStrip";
import QuickDeadlineForm from "@/components/QuickDeadlineForm";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n/uk";
import { api } from "@/lib/api";
import { formatLongDate, urgency } from "@/lib/date";
import { usePageTour } from "@/lib/usePageTour";
import { useSubjects } from "@/lib/subjects";
import { useLoad } from "@/lib/useLoad";
import { useNow } from "@/lib/useNow";
import { useDayPlan } from "@/lib/useNowNext";
import { pairsCountText, upcomingDayHeading } from "@/lib/schedule";
import type { Lesson } from "@/lib/types";

const NEXT_LIMIT = 10;

export default function Today() {
  usePageTour("today");
  const now = useNow();
  const { reload: reloadSubjects } = useSubjects();
  const [adding, setAdding] = useState(false);
  const { data: items, reload } = useLoad(() => api.listDeadlines(null, false), []);
  const changed = () => { reload(); reloadSubjects(); };
  const plan = useDayPlan(now);
  const [openLesson, setOpenLesson] = useState<Lesson | null>(null);

  const open = items ?? [];
  const burning = open.filter((d) => urgency(d.dueAt, now) !== "later");
  const next = open.filter((d) => urgency(d.dueAt, now) === "later").slice(0, NEXT_LIMIT);
  const addButton = (
    <Button data-tour="add-deadline" onClick={() => setAdding(true)}>
      <Plus /> {t("deadlines.add")}
    </Button>
  );

  return (
    <div>
      <PageHeader tour="today" title={t("nav.today")} subtitle={<span className="first-letter:uppercase">{formatLongDate(new Date(now))}</span>} actions={addButton} />

      <ElectivesBanner />

      {plan?.card && (
        <section data-tour="today-plan" className="mb-8 space-y-3">
          <NextLessonCard occ={plan.card} ongoing={plan.ongoing} now={now} />
          {plan.rest.length > 0 && (
            <div>
              <h2 className="mb-2.5 mt-6 text-[13px] font-medium text-muted-foreground">{t("today.pairsToday")}</h2>
              <div className="divide-y overflow-hidden rounded-xl border bg-card">
                {plan.rest.map((o) => (
                  <LessonRow
                    key={`${o.lesson.id}-${o.date}`} occ={o} now={now}
                    linkLabel={t("schedule.openLink")} onOpen={() => setOpenLesson(o.lesson)}
                  />
                ))}
              </div>
            </div>
          )}
        </section>
      )}

      {plan?.day && (
        <section data-tour="today-plan" className="mb-8">
          <div className="mb-2.5 flex items-baseline justify-between gap-3">
            <h2 className="text-[13px] font-medium text-muted-foreground">
              <span className="font-semibold text-foreground">{upcomingDayHeading(plan.day.date, plan.day.daysAhead)}</span>
              <span className="ml-2 tabular-nums">{pairsCountText(plan.day.items.length)}</span>
            </h2>
            <Link to="/schedule" className="text-xs text-muted-foreground hover:text-foreground">{t("today.toSchedule")}</Link>
          </div>
          <div className="divide-y overflow-hidden rounded-xl border bg-card">
            {plan.day.items.map((o, i) => (
              <LessonRow
                key={`${o.lesson.id}-${o.date}`} occ={o} now={now} highlight={i === 0}
                linkLabel={t("schedule.openLink")} onOpen={() => setOpenLesson(o.lesson)}
              />
            ))}
          </div>
        </section>
      )}

      <NextExamCard />

      {items && open.length === 0 && (
        <EmptyState tour="today-empty" icon={CalendarCheck} title={t("today.emptyTitle")} text={t("today.emptyText")} action={addButton} />
      )}

      {open.length > 0 && (
        <div data-tour="today-deadlines" className="space-y-8">
          <section>
            <h2 className="mb-2.5 text-[13px] font-medium text-muted-foreground">{t("today.week")}</h2>
            <WeekStrip items={open} now={now} />
          </section>
          {burning.length > 0 && (
            <section>
              <h2 className="mb-2.5 flex items-center gap-1.5 text-[13px] font-medium text-destructive">
                <Flame className="size-4" /> {t("today.burning")}
              </h2>
              <DeadlineList items={burning} now={now} onChanged={changed} />
            </section>
          )}
          {next.length > 0 && (
            <section>
              <h2 className="mb-2.5 text-[13px] font-medium text-muted-foreground">{t("today.next")}</h2>
              <DeadlineList items={next} now={now} onChanged={changed} />
            </section>
          )}
        </div>
      )}

      {openLesson && <LessonDialog lesson={openLesson} onClose={() => setOpenLesson(null)} />}
      {adding && <QuickDeadlineForm onClose={() => setAdding(false)} onSaved={() => { setAdding(false); reload(); }} />}
    </div>
  );
}
