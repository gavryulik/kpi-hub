import { subjectFill } from "@/lib/color";
import { Archive, ArchiveRestore, ChevronLeft, ClipboardList, MoreHorizontal, Pencil, Plus, Trash2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { Link, useNavigate, useParams, useSearchParams } from "react-router-dom";
import { toast } from "sonner";
import { useConfirm } from "@/components/app/ConfirmProvider";
import DueChip from "@/components/app/DueChip";
import EmptyState from "@/components/app/EmptyState";
import PageHeader from "@/components/app/PageHeader";
import RowMenu from "@/components/app/RowMenu";
import StatusBadge, { StatusPill } from "@/components/app/StatusBadge";
import TeachersList from "@/components/app/TeachersList";
import SubjectTile from "@/components/app/SubjectTile";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { formatCount, t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { assignmentParts, joinParts } from "@/lib/deadlines";
import { deleteSubjectWarning } from "@/lib/materials";
import { useSubjects } from "@/lib/subjects";
import type { Assignment } from "@/lib/types";
import { useLoad } from "@/lib/useLoad";
import { useNow } from "@/lib/useNow";
import { gradingChanged, tourSubjectTab } from "@/lib/events";
import { usePageTour } from "@/lib/usePageTour";
import type { SubjectTab } from "@/lib/tour";
import { ReadOnly } from "@/lib/readOnly";
import { cn } from "@/lib/utils";
import SubjectExams from "@/components/app/SubjectExams";
import ScorePrompt from "@/components/app/ScorePrompt";
import { becameSubmitted, scoreTarget } from "@/lib/score";
import { offerSubmitUndo } from "@/lib/submitUndo";
import { CLOSED } from "@/lib/status";
import { noteSubjectOpened } from "@/lib/search";
import AssignmentForm from "./AssignmentForm";
import GradingTab from "./GradingTab";
import MaterialsTab from "./MaterialsTab";
import SubjectForm from "./SubjectForm";

const tabOf = (value: string | null): SubjectTab => (value === "grading" || value === "materials" ? value : "assignments");

export default function SubjectPage() {
  const id = Number(useParams().id);
  const navigate = useNavigate();
  const confirm = useConfirm();
  const now = useNow();
  const { byId, stats, terms, reload: reloadSubjects } = useSubjects();
  const subject = byId(id);
  const readOnly = subject?.archivedTerm != null;
  const { data: assignments, reload } = useLoad(() => api.listAssignments(id), [id]);
  const [editingSubject, setEditingSubject] = useState(false);
  const [search, setSearch] = useSearchParams();
  const [tab, setTab] = useState<SubjectTab>(tabOf(search.get("tab")));
  const [form, setForm] = useState<{ assignment?: Assignment; itemId?: string } | null>(null);

  // «Здано»: ask for the points of a work that counts for an element
  const [scoring, setScoring] = useState<{ work: Assignment; itemName: string; max: number; undo: boolean } | null>(null);
  // `undo`: the work had an earlier status, offered back once the question is answered
  async function askPoints(work: Assignment, undo = true) {
    try {
      const target = scoreTarget(await api.getGradingSummary(work.subjectId), work.id);
      if (target) return setScoring({ work, ...target, undo });
    } catch (e) {
      toast.error(errorMessage(e));
    }
    if (undo) offerSubmitUndo(work.id);
  }
  function closeScoring() {
    if (scoring?.undo) offerSubmitUndo(scoring.work.id);
    setScoring(null);
  }

  useEffect(() => { if (subject) noteSubjectOpened(id); }, [id, subject]);
  // a link from elsewhere («Завдання», search) may arrive while this page is already open
  useEffect(() => {
    if (search.has("tab")) setTab(tabOf(search.get("tab")));
  }, [search]);
  const wanted = Number(search.get("work")) || null;
  useEffect(() => {
    const work = assignments?.find((a) => a.id === wanted);
    if (!work) return;
    setForm({ assignment: work });
    setSearch({ tab: "assignments" }, { replace: true });
  }, [wanted, assignments, setSearch]);

  // not over a work opened by such a link
  usePageTour("subject", subject !== undefined && form === null && wanted === null);
  useEffect(() => tourSubjectTab.on(setTab), []);
  // saving the РСО may create works and unlink others
  useEffect(() => gradingChanged.on(reload), [reload]);
  if (!subject) return <p className="text-sm text-muted-foreground">{t("subjects.notFound")}</p>;

  const changed = () => { reload(); reloadSubjects(); };

  async function run(fn: () => Promise<unknown>): Promise<boolean> {
    try { await fn(); changed(); return true; } catch (e) { toast.error(errorMessage(e)); return false; }
  }

  async function removeSubject() {
    // the numbers come from the database; if they can not be read the plain question is still asked
    const materials = await api.materialsSummary(id).then(deleteSubjectWarning, () => null);
    const ok = await confirm({
      title: t("confirm.deleteSubject", { name: subject!.name }),
      description: [
        t("confirm.deleteSubjectHint"),
        materials,
        stats[id]?.group && t("combined.deleteWarning", { name: stats[id].group!.name }),
      ].filter(Boolean).join(" "),
      destructive: true,
    });
    if (!ok) return;
    try {
      await api.deleteSubject(id);
      toast.success(t("common.deleted"));
      reloadSubjects();
      navigate("/subjects");
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  async function toArchive() {
    const groupId = stats[id]?.group?.id;
    const pair = groupId === undefined ? undefined : Object.values(stats).find((x) => x.subjectId !== id && x.group?.id === groupId);
    const pairName = pair && byId(pair.subjectId)?.name;
    const ok = await confirm({
      title: t("archive.moveTitle", { name: subject!.name }),
      description: [t("archive.moveHint"), pairName && t("archive.moveWithPair", { name: pairName })].filter(Boolean).join(" "),
      confirmLabel: t("archive.move"),
    });
    if (ok && (await run(() => api.archiveSubjects([id], null)))) toast.success(t("archive.moved"));
  }

  async function fromArchive() {
    if (await run(() => api.restoreSubject(id))) toast.success(t("archive.restored"));
  }

  async function removeAssignment(a: Assignment) {
    const ok = await confirm({ title: t("confirm.deleteAssignment", { name: joinParts(assignmentParts(a)) }), destructive: true });
    if (ok && (await run(() => api.deleteAssignment(a.id)))) toast.success(t("common.deleted"));
  }

  const addButton = readOnly ? null : (
    <Button size="sm" data-tour="add-assignment" onClick={() => setForm({})}>
      <Plus /> {t("assignments.add")}
    </Button>
  );

  const term = terms.find((x) => x.id === subject.archivedTerm);

  return (
    <ReadOnly.Provider value={readOnly}>
    <div>
      <Link to="/subjects" className="mb-4 inline-flex items-center gap-1 text-[13px] text-muted-foreground hover:text-foreground">
        <ChevronLeft className="size-4" /> {t("subjects.back")}
      </Link>
      <PageHeader
        tour="subject"
        leading={<SubjectTile subject={subject} className="size-11 rounded-xl text-sm" />}
        title={subject.name}
        actions={
          <DropdownMenu modal={false}>
            <DropdownMenuTrigger asChild>
              <Button variant="outline" size="icon" aria-label={t("common.actions")}>
                <MoreHorizontal />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-48">
              {readOnly ? (
                <DropdownMenuItem onSelect={fromArchive}>
                  <ArchiveRestore /> {t("archive.restore")}
                </DropdownMenuItem>
              ) : (
                <>
                  <DropdownMenuItem onSelect={() => setEditingSubject(true)}>
                    <Pencil /> {t("common.edit")}
                  </DropdownMenuItem>
                  <DropdownMenuItem onSelect={toArchive}>
                    <Archive /> {t("archive.move")}
                  </DropdownMenuItem>
                </>
              )}
              <DropdownMenuSeparator />
              <DropdownMenuItem variant="destructive" onSelect={removeSubject}>
                <Trash2 /> {t("common.delete")}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        }
      />

      {readOnly && (
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-xl border bg-muted/40 p-3.5">
          <div className="flex min-w-0 items-start gap-2.5 text-sm">
            <Archive className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
            <div className="min-w-0">
              <div className="font-medium">{t("archive.banner", { term: term?.label ?? t("archive.noTerm") })}</div>
              <div className="text-muted-foreground">{t("archive.bannerHint")}</div>
            </div>
          </div>
          <Button variant="outline" size="sm" onClick={fromArchive}><ArchiveRestore /> {t("archive.restore")}</Button>
        </div>
      )}

      <TeachersList subject={subject} />
      <SubjectExams subjectId={subject.id} />

      <Tabs value={tab} onValueChange={(v) => setTab(v as "assignments" | "grading" | "materials")} className="mb-4">
        <div className="flex items-center justify-between">
          <TabsList>
            <TabsTrigger value="assignments" data-tour="tab-assignments">
              {t("subjects.tabAssignments")}
              {assignments && assignments.length > 0 && (
                <span className="ml-1 text-xs tabular-nums text-muted-foreground">{assignments.length}</span>
              )}
            </TabsTrigger>
            <TabsTrigger value="grading" data-tour="tab-grading">{t("grading.tab")}</TabsTrigger>
            <TabsTrigger value="materials" data-tour="tab-materials">{t("materials.tab")}</TabsTrigger>
          </TabsList>
          {tab === "assignments" && assignments && assignments.length > 0 && addButton}
        </div>
      </Tabs>

      {tab === "materials" && <MaterialsTab subjectId={id} />}

      {tab === "grading" && assignments && (
        <GradingTab
          subject={subject}
          assignments={assignments}
          onEditWork={(a) => setForm({ assignment: a })}
          onCreateWork={(itemId) => setForm({ itemId })}
          onWorksChanged={changed}
        />
      )}

      {tab === "assignments" && assignments && assignments.length === 0 && (
        <EmptyState icon={ClipboardList} title={t("assignments.emptyTitle")} text={readOnly ? undefined : t("assignments.emptyText")} action={addButton ?? undefined} />
      )}
      {tab === "assignments" && assignments && assignments.length > 0 && (
        <ul className="overflow-hidden rounded-xl border bg-card">
          <AnimatePresence initial={false}>
            {assignments.map((a, i) => {
              const { head, topic } = assignmentParts(a);
              const closed = CLOSED.has(a.status);
              return (
                <motion.li
                  key={a.id}
                  layout
                  initial={{ opacity: 0, height: 0 }}
                  animate={{ opacity: 1, height: "auto" }}
                  exit={{ opacity: 0, height: 0 }}
                  transition={{ duration: 0.18, ease: "easeOut" }}
                  className="relative border-b last:border-b-0"
                >
                  <span className="absolute inset-y-2 left-0 w-[3px] rounded-r-full" style={{ background: subjectFill(subject.color) }} />
                  <div data-tour={i === 0 ? "assignment-row" : undefined} className="flex h-13 items-center gap-3 pl-4 pr-3">
                    {readOnly ? (
                      <StatusPill status={a.status} />
                    ) : (
                      <StatusBadge
                        status={a.status}
                        onChange={async (s) => {
                          if ((await run(() => api.setAssignmentStatus(a.id, s))) && becameSubmitted(a.status, s)) askPoints(a);
                        }}
                      />
                    )}
                    <button
                      type="button"
                      disabled={readOnly}
                      onClick={() => setForm({ assignment: a })}
                      className={cn("flex min-w-0 flex-1 items-baseline gap-2 text-left outline-none", closed && "text-muted-foreground")}
                    >
                      <span className="max-w-full shrink-0 truncate text-[13.5px] font-medium">{head}</span>
                      {topic && <span className="truncate text-[13px] text-muted-foreground">{topic}</span>}
                    </button>
                    {a.points != null && (
                      <span className="text-xs tabular-nums text-muted-foreground">{formatCount(a.points, "points")}</span>
                    )}
                    {a.deadlineAt ? (
                      <DueChip dueAt={a.deadlineAt} now={now} done={closed} />
                    ) : (
                      <span className="px-2 text-xs text-muted-foreground">{t("assignments.noDeadline")}</span>
                    )}
                    {!readOnly && <RowMenu onEdit={() => setForm({ assignment: a })} onDelete={() => removeAssignment(a)} />}
                  </div>
                </motion.li>
              );
            })}
          </AnimatePresence>
        </ul>
      )}

      {editingSubject && (
        <SubjectForm
          subject={subject}
          onClose={() => setEditingSubject(false)}
          onSaved={() => { setEditingSubject(false); reloadSubjects(); }}
        />
      )}
      {form && (
        <AssignmentForm
          subjectId={id} assignment={form.assignment} itemId={form.itemId}
          onClose={() => setForm(null)}
          onSaved={() => { setForm(null); changed(); }}
          onSubmitted={askPoints}
        />
      )}
      {scoring && <ScorePrompt work={scoring.work} itemName={scoring.itemName} max={scoring.max} onClose={closeScoring} />}
    </div>
    </ReadOnly.Provider>
  );
}
