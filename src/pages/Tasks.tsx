import { ListChecks, Plus } from "lucide-react";
import { useEffect, useState } from "react";
import { Link, useLocation, useSearchParams } from "react-router-dom";
import { toast } from "sonner";
import { useConfirm } from "@/components/app/ConfirmProvider";
import DueChip from "@/components/app/DueChip";
import EmptyState from "@/components/app/EmptyState";
import PageHeader from "@/components/app/PageHeader";
import RowMenu from "@/components/app/RowMenu";
import { StatusPill } from "@/components/app/StatusBadge";
import QuickDeadlineForm from "@/components/QuickDeadlineForm";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { subjectFill } from "@/lib/color";
import { assignmentParts } from "@/lib/deadlines";
import { CLOSED } from "@/lib/status";
import { useSubjects } from "@/lib/subjects";
import { TASK_MODES, TASK_VIEWS, modeFromParam, tasksEmpty } from "@/lib/tasks";
import type { DeadlineItem, ManualDeadline, Subject, Task, TasksMode, TasksView } from "@/lib/types";
import { useLoad } from "@/lib/useLoad";
import { useNow } from "@/lib/useNow";
import { usePageTour } from "@/lib/usePageTour";
import { cn } from "@/lib/utils";

const ALL = "all";
const OWN = "var(--muted-foreground)";

/** The quick form edits deadline items. */
const asItem = (m: ManualDeadline): DeadlineItem => ({ ...m, source: "manual", kind: null, number: null });

/**
 * «Завдання»: what is not handed in across the subjects, with the manual deadlines. A work is only
 * opened from here; a manual deadline is ticked, edited and deleted here.
 */
export default function Tasks() {
  usePageTour("tasks");
  const { subjects, byId } = useSubjects();
  const confirm = useConfirm();
  const now = useNow();
  const [search] = useSearchParams();
  const { key: visit } = useLocation();
  const [mode, setMode] = useState<TasksMode>(modeFromParam(search.get("mode")));
  const [view, setView] = useState<TasksView>("subjects");
  const [filter, setFilter] = useState(ALL);
  const [finished, setFinished] = useState(search.get("done") === "1");
  const [form, setForm] = useState<{ item?: ManualDeadline } | null>(null);
  // ticked a moment ago: struck through before the list is reloaded
  const [flipped, setFlipped] = useState<Set<number>>(new Set());
  const subjectId = filter === ALL ? null : Number(filter);
  const { data, reload } = useLoad(() => api.listTasks({ mode, view, subjectId, finished }), [mode, view, subjectId, finished]);

  // the search may point here while the page is already open, even at the same address again:
  // the filters must not hide what was picked
  useEffect(() => {
    if (!search.has("mode")) return;
    setMode(modeFromParam(search.get("mode")));
    setFilter(ALL);
    setFinished(search.get("done") === "1");
  }, [visit]);

  const unflip = (id: number) => setFlipped((s) => { const n = new Set(s); n.delete(id); return n; });

  async function toggle(m: ManualDeadline) {
    setFlipped((s) => new Set(s).add(m.id));
    try {
      await api.setDeadlineDone(m.id, !m.done);
      setTimeout(() => { reload(); unflip(m.id); }, 450);
    } catch (e) {
      unflip(m.id);
      toast.error(errorMessage(e));
    }
  }

  async function remove(m: ManualDeadline) {
    if (!(await confirm({ title: t("confirm.deleteDeadline", { name: m.title }), destructive: true }))) return;
    try {
      await api.deleteDeadline(m.id);
      toast.success(t("common.deleted"));
      reload();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  const addButton = (
    <Button data-tour="add-deadline" onClick={() => setForm({})}>
      <Plus /> {t("deadlines.add")}
    </Button>
  );

  function row(task: Task, withSubject: boolean) {
    const subject = task.subjectId === null ? undefined : byId(task.subjectId);
    const fill = subject ? subjectFill(subject.color) : OWN;
    const stripe = <span className="absolute inset-y-2 left-0 w-[3px] rounded-r-full" style={{ background: fill }} />;
    const tag = withSubject && <Tag subject={subject} fill={fill} />;

    if (task.source === "manual") {
      const done = flipped.has(task.id) ? !task.done : task.done;
      return (
        <li key={`manual-${task.id}`} className="relative flex h-12 items-center gap-3 pl-4 pr-3">
          {stripe}
          <Checkbox checked={done} onCheckedChange={() => toggle(task)} aria-label={task.title} />
          <span className={cn("min-w-0 flex-1 truncate text-[13.5px] font-medium", done && "text-muted-foreground line-through")}>
            {task.title}
          </span>
          {tag}
          <DueChip dueAt={task.dueAt} now={now} done={done} />
          <RowMenu onEdit={() => setForm({ item: task })} onDelete={() => remove(task)} />
        </li>
      );
    }

    const { head, topic } = assignmentParts(task);
    const closed = CLOSED.has(task.status);
    return (
      <li key={`work-${task.id}`} className="relative">
        {stripe}
        <Link
          to={`/subjects/${task.subjectId}?tab=assignments&work=${task.id}`}
          className="flex h-12 items-center gap-3 pl-4 pr-3 outline-none hover:bg-accent focus-visible:bg-accent"
        >
          <StatusPill status={task.status} />
          <span className={cn("flex min-w-0 flex-1 items-baseline gap-2", closed && "text-muted-foreground")}>
            <span className="max-w-full shrink-0 truncate text-[13.5px] font-medium">{head}</span>
            {topic && <span className="truncate text-[13px] text-muted-foreground">{topic}</span>}
          </span>
          {tag}
          {task.deadlineAt ? (
            <DueChip dueAt={task.deadlineAt} now={now} done={closed} />
          ) : (
            <span className="px-2 text-xs whitespace-nowrap text-muted-foreground">{t("assignments.noDeadline")}</span>
          )}
          <span className="w-7 shrink-0" />
        </Link>
      </li>
    );
  }

  return (
    <div>
      <PageHeader tour="tasks" title={t("nav.tasks")} actions={addButton} />

      <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
        <Tabs data-tour="tasks-mode" value={mode} onValueChange={(v) => setMode(v as TasksMode)}>
          <TabsList>
            {TASK_MODES.map((m) => <TabsTrigger key={m} value={m} className="px-2.5">{t(`tasks.modes.${m}`)}</TabsTrigger>)}
          </TabsList>
        </Tabs>
        <Tabs data-tour="tasks-view" value={view} onValueChange={(v) => setView(v as TasksView)}>
          <TabsList>
            {TASK_VIEWS.map((v) => <TabsTrigger key={v} value={v} className="px-2.5">{t(`tasks.views.${v}`)}</TabsTrigger>)}
          </TabsList>
        </Tabs>
      </div>
      <div data-tour="tasks-filters" className="mb-4 flex w-fit flex-wrap items-center gap-4">
        <Select value={filter} onValueChange={setFilter}>
          <SelectTrigger className="w-56"><SelectValue /></SelectTrigger>
          <SelectContent>
            <SelectItem value={ALL}>{t("deadlines.filterAll")}</SelectItem>
            {subjects.map((s) => (
              <SelectItem key={s.id} value={String(s.id)}>
                <span className="size-2 shrink-0 rounded-[2px]" style={{ background: subjectFill(s.color) }} />
                {s.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <Tabs value={finished ? "done" : "active"} onValueChange={(v) => setFinished(v === "done")}>
          <TabsList>
            <TabsTrigger value="active" className="px-2.5">{t("tasks.states.active")}</TabsTrigger>
            <TabsTrigger value="done" className="px-2.5">{t("tasks.states.done")}</TabsTrigger>
          </TabsList>
        </Tabs>
      </div>

      {data && data.groups.length === 0 && (
        <EmptyState
          tour="tasks-empty" icon={ListChecks} title={tasksEmpty(mode, data.total, finished)}
          text={data.total === 0 ? t("tasks.nothingYetText") : undefined}
          action={data.total === 0 ? addButton : undefined}
        />
      )}

      {data && data.groups.length > 0 && (
        <div data-tour="tasks-list" className="space-y-3">
          {data.groups.map((group) => {
            const subject = group.subjectId === null ? undefined : byId(group.subjectId);
            return (
              <section key={group.subjectId ?? "own"} className="overflow-hidden rounded-xl border bg-card">
                {data.view === "subjects" && (
                  <h2 className="flex items-center gap-2 border-b px-4 py-2 text-[13px] font-medium">
                    <span className="size-2.5 shrink-0 rounded-[3px]" style={{ background: subject ? subjectFill(subject.color) : OWN }} />
                    {subject ? (
                      <Link to={`/subjects/${subject.id}`} className="truncate hover:underline">{subject.name}</Link>
                    ) : (
                      <span>{t("tasks.own")}</span>
                    )}
                  </h2>
                )}
                <ul className="divide-y">{group.tasks.map((task) => row(task, data.view === "date"))}</ul>
              </section>
            );
          })}
        </div>
      )}

      {form && (
        <QuickDeadlineForm
          item={form.item && asItem(form.item)} defaultSubjectId={subjectId}
          onClose={() => setForm(null)}
          onSaved={() => { setForm(null); reload(); }}
        />
      )}
    </div>
  );
}

/** The subject of a row in the date view. Not a link: the row itself may be one. */
function Tag({ subject, fill }: { subject?: Subject; fill: string }) {
  return (
    <span className="inline-flex max-w-32 shrink-0 items-center gap-1.5 text-xs text-muted-foreground" title={subject?.name}>
      <span className="size-2 shrink-0 rounded-[2px]" style={{ background: fill }} />
      <span className="truncate">{subject ? subject.shortName || subject.name : t("tasks.own")}</span>
    </span>
  );
}
