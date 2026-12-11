import { CalendarArrowDown, CalendarDays, CloudOff, EyeOff, Plus, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { toast } from "sonner";
import CalendarExportDialog from "@/components/app/CalendarExportDialog";
import ElectivesBanner from "@/components/app/ElectivesBanner";
import EmptyState from "@/components/app/EmptyState";
import LessonDialog from "@/components/app/LessonDialog";
import LessonRow from "@/components/app/LessonRow";
import ManualLessonForm from "@/components/app/ManualLessonForm";
import PageHeader from "@/components/app/PageHeader";
import SessionView from "@/components/app/SessionView";
import UnboundDisciplines from "@/components/app/UnboundDisciplines";
import { Button } from "@/components/ui/button";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { t, type TextKey } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { formatDateTime, isoToKyiv } from "@/lib/date";
import { scheduleChanged } from "@/lib/events";
import { addDays, emptySchedule, unboundDisciplines, weekMonday } from "@/lib/schedule";
import { refreshSchedule } from "@/lib/scheduleSync";
import { usePageTour } from "@/lib/usePageTour";
import type { Lesson, Occurrence, Profile, ScheduleView } from "@/lib/types";
import { useExams } from "@/lib/useExams";
import { useNow } from "@/lib/useNow";
import { cn } from "@/lib/utils";

const ddmm = (date: string) => `${date.slice(8, 10)}.${date.slice(5, 7)}`;

export default function Schedule() {
  usePageTour("schedule");
  const navigate = useNavigate();
  const now = useNow();
  const [profile, setProfile] = useState<Profile | null>(null);
  const [view, setView] = useState<ScheduleView | null>(null);
  const [week, setWeek] = useState<1 | 2>(1);
  const [occ, setOcc] = useState<Occurrence[]>([]);
  const [busy, setBusy] = useState(false);
  const [open, setOpen] = useState<Lesson | null>(null);
  const [manual, setManual] = useState<{ lesson?: Lesson } | null>(null);
  const [exporting, setExporting] = useState(false);
  const firstLoad = useRef(true);
  const [search] = useSearchParams();
  const [mode, setMode] = useState<"lessons" | "session">(search.get("tab") === "session" ? "session" : "lessons");
  // the search may point here while the page is already open
  useEffect(() => { if (search.get("tab") === "session") setMode("session"); }, [search]);
  const exams = useExams();

  const load = useCallback(async () => {
    try {
      const [p, v] = await Promise.all([api.getProfile(), api.getSchedule()]);
      setProfile(p);
      setView(v);
      if (firstLoad.current) {
        firstLoad.current = false;
        setWeek(v.currentWeek ?? 1);
      }
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }, []);

  useEffect(() => {
    load();
    return scheduleChanged.on(load);
  }, [load]);

  const monday = view ? weekMonday(view.currentMonday, view.currentWeek, week) : null;
  useEffect(() => {
    if (!monday) return;
    api.getOccurrences(monday, addDays(monday, 6)).then(setOcc).catch((e) => toast.error(errorMessage(e)));
  }, [monday, view]);

  async function refresh() {
    setBusy(true);
    try {
      await refreshSchedule(true, true);
      toast.success(t("schedule.refreshed"));
    } catch (e) {
      const at = view?.meta.fetchedAt;
      toast.error(at && view?.lessons.length ? t("schedule.refreshFailedCached", { date: formatDateTime(at) }) : errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  async function setCurrentWeek(w: 1 | 2) {
    try {
      await api.setCurrentWeek(w);
      setWeek(w);
      scheduleChanged.emit();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  if (!view || !profile) return null;

  // one «Оновлено» line, about what the open tab shows
  const fetchedAt = mode === "session" ? exams?.meta.fetchedAt : view.meta.fetchedAt;

  const today = isoToKyiv(new Date(now).toISOString()).date;
  const hasLessons = view.lessons.length > 0;
  const empty = hasLessons ? null : emptySchedule(view, profile.groupId, profile.group);
  const days = [1, 2, 3, 4, 5, 6, 7]
    .map((d) => ({ d, date: addDays(monday!, d - 1) }))
    .filter(({ d, date }) => d < 7 || occ.some((o) => o.date === date));

  const refreshButton = profile.groupId ? (
    <Button data-tour="schedule-refresh" variant="outline" onClick={refresh} disabled={busy}>
      <RefreshCw className={cn(busy && "animate-spin")} /> {t("schedule.refresh")}
    </Button>
  ) : null;
  const addButton = (
    <Button data-tour="schedule-add" variant={hasLessons ? "outline" : "default"} onClick={() => setManual({})}>
      <Plus /> {t("schedule.addLesson")}
    </Button>
  );

  // anything to put in a calendar: classes or a session entry with a date
  const canExport = hasLessons || !!exams?.exams.some((e) => e.status === "active" && e.startsAt);
  const exportButton = canExport ? (
    // a narrow window keeps only the icon (three buttons would not fit next to the title)
    <Button variant="outline" onClick={() => setExporting(true)} title={t("calendar.export")}>
      <CalendarArrowDown /> <span className="max-lg:sr-only">{t("calendar.export")}</span>
    </Button>
  ) : null;
  const lessonActions = hasLessons && mode === "lessons";

  return (
    <div>
      <PageHeader
        tour="schedule"
        title={t("nav.schedule")}
        subtitle={
          (view.meta.groupName || fetchedAt) && (
            <span className="flex flex-wrap gap-x-3">
              {view.meta.groupName && <span className="font-medium text-foreground">{view.meta.groupName}</span>}
              <span>
                {fetchedAt
                  ? t("schedule.updatedAt", { date: formatDateTime(fetchedAt) })
                  : t("schedule.neverUpdated")}
              </span>
            </span>
          )
        }
        actions={(lessonActions || canExport) && <>{lessonActions && <>{addButton}{refreshButton}</>}{exportButton}</>}
      />

      {(hasLessons || exams?.exams.length || profile.groupId) && (
        <Tabs data-tour="schedule-mode" value={mode} onValueChange={(v) => setMode(v as "lessons" | "session")} className="mb-5">
          <TabsList>
            <TabsTrigger value="lessons">{t("session.tabLessons")}</TabsTrigger>
            <TabsTrigger value="session">
              {t("session.tabSession")}
              {exams && exams.exams.some((e) => e.changed) && <span className="ml-1.5 size-1.5 rounded-full bg-warning" />}
            </TabsTrigger>
          </TabsList>
        </Tabs>
      )}

      {mode === "lessons" && <ElectivesBanner />}

      {mode === "session" && <SessionView view={exams} groupId={profile.groupId} />}

      {mode === "lessons" && (empty === "noGroup" || empty === "unknownGroup") && (
        <EmptyState
          tour="schedule-empty"
          icon={CalendarDays}
          title={empty === "noGroup" ? t("schedule.emptyNoGroupTitle") : t("schedule.emptyUnknownGroupTitle", { name: profile.group.trim() })}
          text={t(empty === "noGroup" ? "schedule.emptyNoGroupText" : "schedule.emptyUnknownGroupText")}
          action={
            <div className="flex gap-2">
              <Button onClick={() => navigate("/settings")}>{t("schedule.goSettings")}</Button>
              <Button variant="outline" onClick={() => setManual({})}><Plus /> {t("schedule.addLesson")}</Button>
            </div>
          }
        />
      )}
      {mode === "lessons" && (empty === "notLoaded" || empty === "notPublished") && (
        <EmptyState
          tour="schedule-empty"
          icon={empty === "notLoaded" ? CloudOff : CalendarDays}
          title={t(empty === "notLoaded" ? "schedule.emptyNotLoadedTitle" : "schedule.emptyNotPublishedTitle")}
          text={t(empty === "notLoaded" ? "schedule.emptyNotLoadedText" : "schedule.emptyNotPublishedText")}
          action={<div className="flex gap-2">{addButton}{refreshButton}</div>}
        />
      )}
      {mode === "lessons" && empty === "allHidden" && (
        <EmptyState
          tour="schedule-empty"
          icon={EyeOff}
          title={t("schedule.emptyHiddenTitle")}
          text={t("schedule.emptyHiddenText")}
          action={
            <div className="flex gap-2">
              <Button onClick={() => navigate("/settings")}>{t("schedule.goSettings")}</Button>
              {addButton}
            </div>
          }
        />
      )}

      {mode === "lessons" && hasLessons && (
        <>
          <UnboundDisciplines names={unboundDisciplines(view.lessons)} />

          <div className="mb-5 flex flex-wrap items-center justify-between gap-3">
            <Tabs data-tour="schedule-weeks" value={String(week)} onValueChange={(v) => setWeek(Number(v) as 1 | 2)}>
              <TabsList>
                {([1, 2] as const).map((w) => (
                  <TabsTrigger key={w} value={String(w)}>
                    {t(w === 1 ? "schedule.week1" : "schedule.week2")}
                    {view.currentWeek === w && (
                      <span className="ml-1.5 rounded bg-primary/12 px-1.5 text-[10.5px] font-medium text-brand">
                        {t("schedule.currentWeek")}
                      </span>
                    )}
                  </TabsTrigger>
                ))}
              </TabsList>
            </Tabs>
            <span className="text-[13px] tabular-nums text-muted-foreground">
              {ddmm(monday!)} - {ddmm(addDays(monday!, 6))}
            </span>
          </div>

          {view.currentWeek === null && (
            <div className="mb-5 flex flex-wrap items-center gap-2 rounded-xl border border-dashed px-4 py-3 text-sm">
              <span className="mr-auto text-muted-foreground">{t("schedule.weekUnknown")}</span>
              <Button size="sm" variant="outline" onClick={() => setCurrentWeek(1)}>{t("schedule.setWeek1")}</Button>
              <Button size="sm" variant="outline" onClick={() => setCurrentWeek(2)}>{t("schedule.setWeek2")}</Button>
            </div>
          )}

          <div className="space-y-6">
            {days.map(({ d, date }) => {
              const list = occ.filter((o) => o.date === date);
              const isToday = date === today;
              return (
                <section key={date}>
                  <h2 className={cn("mb-2 flex items-baseline gap-2 text-[13px] font-medium", isToday ? "text-brand" : "text-muted-foreground")}>
                    {t(`schedule.days.d${d}` as TextKey)}
                    <span className="font-normal tabular-nums">{ddmm(date)}</span>
                  </h2>
                  <div className="overflow-hidden rounded-xl border bg-card">
                    {list.length === 0 ? (
                      <p className="px-4 py-3 text-xs text-muted-foreground">{t("schedule.noPairs")}</p>
                    ) : (
                      <div className="divide-y">
                        {list.map((o) => (
                          <LessonRow key={`${o.lesson.id}-${o.date}`} occ={o} now={now} onOpen={() => setOpen(o.lesson)} />
                        ))}
                      </div>
                    )}
                  </div>
                </section>
              );
            })}
          </div>
        </>
      )}

      {open && (
        <LessonDialog
          lesson={open}
          onClose={() => setOpen(null)}
          onEditManual={(l) => { setOpen(null); setManual({ lesson: l }); }}
        />
      )}
      {manual && <ManualLessonForm lesson={manual.lesson} onClose={() => setManual(null)} />}
      {exporting && <CalendarExportDialog today={today} exams={exams?.exams} onClose={() => setExporting(false)} />}
    </div>
  );
}
