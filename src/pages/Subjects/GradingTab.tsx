import { subjectFill } from "@/lib/color";
import { CheckCircle2, CircleAlert, Download, FileText, Link2, ListPlus, MoreHorizontal, Settings2, Share2, Target, TriangleAlert } from "lucide-react";
import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { toast } from "sonner";
import { useConfirm } from "@/components/app/ConfirmProvider";
import DetachedWorks from "@/components/app/DetachedWorks";
import { BetaTag } from "@/components/app/BetaBadge";
import CombinedCard from "@/components/app/CombinedCard";
import MergeDialog from "@/components/app/MergeDialog";
import EmptyState from "@/components/app/EmptyState";
import GoalCalculator from "@/components/app/GoalCalculator";
import GradePill from "@/components/app/GradePill";
import InfoTip from "@/components/app/InfoTip";
import GradingEditor from "@/components/app/GradingEditor";
import ScoreSlot from "@/components/app/ScoreSlot";
import RsoImportDialog from "@/components/app/RsoImportDialog";
import RsoShareDialog from "@/components/app/RsoShareDialog";
import SyllabusDialog from "@/components/app/SyllabusDialog";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { Button } from "@/components/ui/button";
import { formatCount, formatNumber, t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { gradingChanged } from "@/lib/events";
import { admissionLine, creditLine, usedNumbers, verdictTone, workKindFor, type VerdictTone } from "@/lib/grading";
import { assignmentParts, joinParts } from "@/lib/deadlines";
import { slotNumbers } from "@/lib/workForm";
import type { Assignment, AssignmentInput, GradingItemSummary, Subject } from "@/lib/types";
import { useReadOnly } from "@/lib/readOnly";
import { useSubjects } from "@/lib/subjects";
import { useLoad } from "@/lib/useLoad";
import { cn } from "@/lib/utils";

const toInput = (a: Assignment, points: number | null): AssignmentInput => ({
  subjectId: a.subjectId, kind: a.kind, number: a.number, title: a.title, description: a.description,
  deadlineAt: a.deadlineAt, status: a.status, points, rsoItem: a.rsoItem, rsoDetached: a.rsoDetached,
});

const verdictClass: Record<VerdictTone, string> = {
  good: "text-success",
  warn: "text-warning",
  bad: "text-destructive",
};

/** «Оцінювання»: РСО of the subject, points per work, grade, admission, forecast, goal calculator. */
export default function GradingTab({
  subject, assignments, onEditWork, onCreateWork, onWorksChanged,
}: {
  subject: Subject;
  assignments: Assignment[];
  onEditWork: (a: Assignment) => void;
  onCreateWork: (itemId: string) => void;
  /** Called after this tab created or changed a work (reload the works list). */
  onWorksChanged: () => void;
}) {
  const [version, setVersion] = useState(0);
  const [editing, setEditing] = useState(false);
  const [syllabus, setSyllabus] = useState(false);
  const [merging, setMerging] = useState(false);
  const [rsoDialog, setRsoDialog] = useState<"share" | "import" | null>(null);
  const confirm = useConfirm();
  const readOnly = useReadOnly();
  const { byId } = useSubjects();
  const { data } = useLoad(
    () => Promise.all([api.getGrading(subject.id), api.getGradingSummary(subject.id), api.getGradingGroup(subject.id), api.missingWorks(subject.id)]),
    [subject.id, assignments, version],
  );
  useEffect(() => gradingChanged.on(() => setVersion((v) => v + 1)), []);
  if (!data) return null;
  const [grading, summary, group, missing] = data;
  const position = group ? group.parts.findIndex((p) => p.subjectId === subject.id) : -1;
  const partner = group ? byId(group.parts[1 - position]?.subjectId ?? null) : undefined;

  const editor = (
    <>
      {editing && (
        <GradingEditor
          subjectId={subject.id} subjectName={subject.name} initial={grading} onClose={() => setEditing(false)}
          part={group ? { number: position + 1, max: group.parts[position].maxPoints, controlType: group.controlType, groupName: group.name } : undefined}
        />
      )}
      {merging && <MergeDialog subject={subject} group={group} onClose={() => setMerging(false)} />}
      {rsoDialog === "share" && <RsoShareDialog subjectId={subject.id} combined={!!group} onClose={() => setRsoDialog(null)} />}
      {rsoDialog === "import" && (
        <RsoImportDialog subject={subject} group={group} hasData={!!grading || assignments.length > 0} onClose={() => setRsoDialog(null)} />
      )}
      {syllabus && <SyllabusDialog subjectId={subject.id} hasRso={!!grading} yearly={!!grading?.yearly} onClose={() => setSyllabus(false)} />}
    </>
  );

  const mergeButton = (
    <Button variant="outline" size="sm" onClick={() => setMerging(true)}>
      <Link2 /> {t("combined.open")}
    </Button>
  );

  // an archived subject: its rules can still be shared, nothing else changes
  const shareOnly = (
    <Button variant="outline" size="sm" onClick={() => setRsoDialog("share")}><Share2 /> {t("rso.share")}</Button>
  );
  const rsoMenu = readOnly ? shareOnly : (
    <DropdownMenu modal={false}>
      <DropdownMenuTrigger asChild>
        <Button variant="outline" size="icon-sm" aria-label={t("rso.menu")}><MoreHorizontal /></Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-52">
        <DropdownMenuItem onSelect={() => setRsoDialog("share")}><Share2 /> {t("rso.share")}</DropdownMenuItem>
        <DropdownMenuItem onSelect={() => setRsoDialog("import")}><Download /> {t("rso.import")}</DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );

  async function split() {
    const ok = await confirm({ title: t("combined.splitTitle", { name: group!.name }), description: t("combined.splitHint"), confirmLabel: t("combined.split") });
    if (!ok) return;
    try {
      await api.dissolveGradingGroup(subject.id);
      gradingChanged.emit();
      toast.success(t("combined.splitDone"));
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  async function createMissing() {
    const count = formatCount(missing, "worksAcc");
    const ok = await confirm({ title: t("grading.createMissingTitle", { count }), description: t("grading.createMissingHint"), confirmLabel: t("grading.createMissingConfirm") });
    if (!ok) return;
    try {
      const n = await api.createMissingWorks(subject.id);
      gradingChanged.emit();
      toast.success(t("grading.worksCreated", { count: formatCount(n, "worksAcc") }));
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  if (!summary) {
    return (
      <>
        <EmptyState
          tour="grading-root"
          icon={Target}
          title={t("grading.emptyTitle")}
          text={readOnly ? t("grading.archivedEmpty") : t("grading.emptyText")}
          action={readOnly ? undefined : 
            <div className="flex flex-wrap justify-center gap-2">
              <Button size="sm" onClick={() => setSyllabus(true)}><FileText /> {t("syllabus.add")} <BetaTag /></Button>
              <Button variant="outline" size="sm" onClick={() => setEditing(true)}><Settings2 /> {t("grading.setup")}</Button>
              {mergeButton}
              <Button variant="outline" size="sm" onClick={() => setRsoDialog("import")}><Download /> {t("rso.import")}</Button>
            </div>
          }
        />
        {editor}
      </>
    );
  }

  async function commit(item: GradingItemSummary, slotIndex: number, emptyNumber: number, points: number | null) {
    const slot = item.slots[slotIndex];
    try {
      if (slot.assignmentId !== null) {
        const work = assignments.find((a) => a.id === slot.assignmentId);
        if (!work) return;
        await api.updateAssignment(work.id, toInput(work, points));
      } else if (points !== null) {
        const kind = workKindFor(item.kind);
        const numbered = kind !== "other";
        await api.createAssignment({
          subjectId: subject.id,
          kind,
          number: numbered ? emptyNumber : null,
          title: numbered ? "" : item.count > 1 ? `${item.name} ${emptyNumber}` : item.name,
          description: "",
          deadlineAt: null,
          status: "done",
          points,
          // the points were typed into this element's slot, so the link is explicit
          rsoItem: item.id,
          rsoDetached: false,
        });
      }
      onWorksChanged();
      gradingChanged.emit();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  /** Link a work to an item (also ends "detached"); used for moving extras and for «Без елемента РСО». */
  async function bind(work: Assignment, itemId: string) {
    try {
      await api.updateAssignment(work.id, { ...toInput(work, work.points), rsoItem: itemId, rsoDetached: false });
      toast.success(t("grading.detached.bound"));
      onWorksChanged();
      gradingChanged.emit();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  async function removeWork(work: Assignment) {
    const name = joinParts(assignmentParts(work));
    if (!(await confirm({ title: t("grading.extraDeleteTitle", { name }), destructive: true }))) return;
    try {
      await api.deleteAssignment(work.id);
      toast.success(t("common.deleted"));
      onWorksChanged();
      gradingChanged.emit();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  const adm = summary.admission;
  const yearPart = summary.year?.parts.find((p) => p.half === summary.year!.current) ?? null;
  // a yearly subject: the elements under the semester they belong to
  const itemGroups = summary.year
    ? ([1, 2] as const).map((half) => ({ half, items: summary.items.filter((i) => i.semester === half) })).filter((g) => g.items.length > 0)
    : [{ half: null, items: summary.items }];
  const detachedWorks = summary.unassigned
    .map((id) => assignments.find((a) => a.id === id))
    .filter((a): a is Assignment => !!a);
  const thr = formatNumber(adm?.threshold ?? 0);

  return (
    <div data-tour="grading-root" className="space-y-6">
      {group ? (
        <div className="grid gap-3 rounded-xl border border-primary/30 bg-primary/[0.06] p-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <p className="min-w-0 text-sm">
              <span className="font-medium">{t("combined.badge", { name: group.name })}</span>
              {partner && (
                <>
                  {" "}{t("combined.with")}{" "}
                  <Link to={`/subjects/${partner.id}?tab=grading`} className="font-medium text-brand hover:underline">{partner.name}</Link>
                </>
              )}
            </p>
            <div className="flex flex-wrap gap-2">
              {!readOnly && (
                <>
                  <Button variant="outline" size="sm" onClick={() => setEditing(true)}><Settings2 /> {t("grading.setup")}</Button>
                  <Button variant="outline" size="sm" onClick={() => setMerging(true)}>{t("combined.settings")}</Button>
                  <Button variant="ghost" size="sm" onClick={split}>{t("combined.split")}</Button>
                </>
              )}
              {rsoMenu}
            </div>
          </div>
          {/* an archived subject is read-only: no hints about adding elements (BUG-15) */}
          {!readOnly && <p className="text-xs text-muted-foreground">{t("combined.noSyllabus")}</p>}
        </div>
      ) : readOnly ? (
        <div className="flex justify-end">{shareOnly}</div>
      ) : (
        <div className="flex flex-wrap justify-end gap-2">
          {mergeButton}
          <Button variant="outline" size="sm" onClick={() => setSyllabus(true)}>
            <FileText /> {t("syllabus.add")} <BetaTag />
          </Button>
          <Button variant="outline" size="sm" onClick={() => setEditing(true)}>
            <Settings2 /> {t("grading.setup")}
          </Button>
          {rsoMenu}
        </div>
      )}

      <div className="grid gap-3 md:grid-cols-2">
        <div className="rounded-xl border bg-card p-4">
          {yearPart ? (
            <>
              {/* «Річний предмет»: the semester that goes on now, the year below */}
              <div className="mb-2 flex items-center gap-2 text-[13px] font-medium text-muted-foreground">
                {t("grading.yearly.earnedHalf", { n: yearPart.half })}
                <span className="rounded-md bg-muted px-1.5 py-0.5 text-[11px]">{t("grading.yearly.badge")}</span>
              </div>
              <div className="flex items-center gap-3">
                <span className="text-3xl font-semibold tabular-nums tracking-tight">{formatNumber(yearPart.earned)}</span>
                <span className="text-sm text-muted-foreground">{t("grading.yearly.ofMax", { max: formatNumber(yearPart.max) })}</span>
                {summary.grade && <GradePill grade={summary.grade.grade} className="ml-auto" />}
              </div>
              <p className="mt-2 text-sm font-medium tabular-nums">
                {t("grading.yearly.yearLine", { earned: formatNumber(summary.earned) })}
                {summary.year!.current === 1 && <span className="font-normal text-muted-foreground"> · {t("grading.yearly.gradeAtEnd")}</span>}
              </p>
            </>
          ) : (
            <>
              <div className="mb-2 text-[13px] font-medium text-muted-foreground">{t("grading.earned")}</div>
              <div className="flex items-center gap-3">
                <span className="text-3xl font-semibold tabular-nums tracking-tight">{formatNumber(summary.earned)}</span>
                <span className="text-sm text-muted-foreground">{t("grading.outOf", { max: 100 })}</span>
                {summary.grade && <GradePill grade={summary.grade.grade} className="ml-auto" />}
              </div>
            </>
          )}
          <p className="mt-2 text-sm text-muted-foreground">
            {summary.forecast.remainingMax <= 1e-9
              ? t("grading.allWorksDone")
              : t("grading.stillPossible", { count: formatCount(summary.forecast.remainingMax, "points") })}
          </p>
          {summary.forecast.bonusLeft > 1e-9 && (
            <p className="mt-0.5 text-sm text-muted-foreground">{t("grading.bonusLeft", { count: formatNumber(summary.forecast.bonusLeft) })}</p>
          )}
        </div>

        {adm && (
          <div className="rounded-xl border bg-card p-4">
            <div className="mb-2 flex items-center gap-1.5 text-[13px] font-medium text-muted-foreground">
              {t("grading.admission")}
              <InfoTip>
                {summary.verdict === "admitted_to_exam" && t("grading.admittedText", { threshold: thr })}
                {summary.verdict === "possible" && t("grading.possibleText", { threshold: thr, max: formatNumber(adm.maxReachable) })}
                {summary.verdict === "not_admitted" && t("grading.impossibleText", { threshold: thr, max: formatNumber(adm.maxReachable) })}
                {summary.verdict === "no_admission" && t("grading.verdict.noAdmission")}
              </InfoTip>
            </div>
            <div className={cn("flex items-center gap-2 text-lg font-semibold", verdictClass[verdictTone(summary.verdict)])}>
              {verdictTone(summary.verdict) === "good" ? <CheckCircle2 className="size-5" /> : verdictTone(summary.verdict) === "warn" ? <CircleAlert className="size-5" /> : <TriangleAlert className="size-5" />}
              {admissionLine(summary.verdict, adm.toGo)}
            </div>
            {summary.year?.current === 1 && <p className="mt-1 text-sm text-muted-foreground">{t("grading.yearly.admissionAtEnd")}</p>}
          </div>
        )}
        {summary.controlType === "credit" && summary.forecast.credit && (
          <div className="rounded-xl border bg-card p-4">
            <div className="mb-2 flex items-center gap-1.5 text-[13px] font-medium text-muted-foreground">
              {t("grading.credit.goalName")}
              <InfoTip>
                <span className="block">
                  {summary.verdict === "credited"
                    ? t("grading.credit.creditedText", { earned: formatNumber(summary.earned), grade: summary.grade?.grade ?? "" })
                    : summary.forecast.credit.reachable
                      ? t("grading.credit.needMore", { count: formatCount(summary.forecast.credit.needed, "points") })
                      : t("grading.credit.unreachable")}
                </span>
                {summary.verdict !== "credited" && (summary.group?.creditWork ?? true) && (
                  <span className="mt-1.5 block">{t("grading.credit.workNote")}</span>
                )}
              </InfoTip>
            </div>
            <div className={cn("flex items-center gap-2 text-lg font-semibold", verdictClass[verdictTone(summary.verdict)])}>
              {summary.verdict === "credited" ? <CheckCircle2 className="size-5" /> : <CircleAlert className="size-5" />}
              {creditLine(summary.forecast.credit)}
            </div>
            {summary.year?.current === 1 && <p className="mt-1 text-sm text-muted-foreground">{t("grading.yearly.creditAtEnd")}</p>}
          </div>
        )}
      </div>

      {summary.group && <CombinedCard group={summary.group} total={summary.earned} />}

      {!readOnly && <GoalCalculator summary={summary} />}

      <section>
        <h2 className="mb-2.5 text-[13px] font-medium text-muted-foreground">
          {summary.group ? t("combined.partItems", { n: summary.group.position + 1 }) : t("grading.items")}
        </h2>
        {missing > 0 && !readOnly && (
          <div className="mb-3 flex justify-end">
            <Button variant="outline" size="sm" onClick={createMissing}><ListPlus /> {t("grading.createMissing")}</Button>
          </div>
        )}
        {summary.items.length === 0 && (
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-dashed p-4">
            <span className="text-sm text-muted-foreground">{t("combined.partEmpty")}</span>
            {!readOnly && <Button size="sm" onClick={() => setEditing(true)}><Settings2 /> {t("grading.setup")}</Button>}
          </div>
        )}
        {itemGroups.map((group) => (
        <div key={group.half ?? "all"} className="mb-4 space-y-3 last:mb-0">
          {group.half !== null && (
            <h3 className="text-[13px] font-medium">
              {t("grading.yearly.half", { n: group.half })}
              {summary.year && (
                <span className="ml-2 font-normal tabular-nums text-muted-foreground">
                  {formatNumber(summary.year.parts.find((p) => p.half === group.half)?.earned ?? 0)} / {formatNumber(summary.year.parts.find((p) => p.half === group.half)?.max ?? 0)}
                </span>
              )}
            </h3>
          )}
          {group.items.map((item) => {
            const numbers = slotNumbers(item, summary.items, usedNumbers(assignments, workKindFor(item.kind)));
            let emptyIdx = 0;
            const pct = item.totalMax > 0 ? Math.min(100, (item.earned / item.totalMax) * 100) : 0;
            return (
              <div key={item.id} className="overflow-hidden rounded-xl border bg-card">
                <div className="flex items-center justify-between gap-3 border-b px-4 py-2.5">
                  <span className="truncate text-sm font-medium">{item.name}</span>
                  <span className="text-sm tabular-nums text-muted-foreground">
                    {t("grading.itemTotal", { earned: formatNumber(item.earned), total: formatNumber(item.totalMax) })}
                  </span>
                </div>
                {item.slots.some((x) => x.extra) && (
                  <p className="border-b border-warning/30 bg-warning/12 px-4 py-2 text-xs text-warning">
                    <span className="font-medium">
                      {t("grading.extraWarning", { count: item.slots.filter((x) => x.extra).length })}.
                    </span>{" "}
                    {t("grading.extraHint")}
                  </p>
                )}
                <div className="h-1 bg-muted">
                  <div className="h-full transition-[width] duration-300" style={{ width: `${pct}%`, background: subjectFill(subject.color) }} />
                </div>
                <div className="divide-y">
                  {item.slots.map((slot, i) => {
                    const emptyNumber = slot.assignmentId === null ? numbers[emptyIdx++] : 0;
                    return (
                      <ScoreSlot
                        key={slot.assignmentId ?? `empty-${i}`}
                        item={item}
                        slot={slot}
                        emptyNumber={emptyNumber}
                        onCommit={(p) => commit(item, i, emptyNumber, p)}
                        extra={
                          slot.extra && slot.assignmentId !== null
                            ? {
                                targets: summary.items.filter((x) => x.id !== item.id).map((x) => ({ id: x.id, name: x.name })),
                                onMove: (itemId) => {
                                  const w = assignments.find((a) => a.id === slot.assignmentId);
                                  if (w) bind(w, itemId);
                                },
                                onDelete: () => {
                                  const w = assignments.find((a) => a.id === slot.assignmentId);
                                  if (w) removeWork(w);
                                },
                              }
                            : undefined
                        }
                        onCreate={() => onCreateWork(item.id)}
                        onOpen={() => {
                          const w = assignments.find((a) => a.id === slot.assignmentId);
                          if (w) onEditWork(w);
                        }}
                      />
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>
        ))}
      </section>

      <DetachedWorks works={detachedWorks} items={summary.items} onBind={bind} />
      {editor}
    </div>
  );
}
