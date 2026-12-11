import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import BulkDialog, { type BulkResult } from "@/components/app/BulkDialog";
import BulkTrigger from "@/components/app/BulkTrigger";
import FormDialog from "@/components/app/FormDialog";
import FormField from "@/components/app/FormField";
import { STATUS_STYLE } from "@/components/app/StatusBadge";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { formatCount, formatNumber, t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { kindFromPrefix, parseRange } from "@/lib/bulk";
import { isoToKyiv, kyivToIso } from "@/lib/date";
import { gradingChanged } from "@/lib/events";
import { becameSubmitted } from "@/lib/score";
import { canMoveTo } from "@/lib/status";
import { offerSubmitUndo } from "@/lib/submitUndo";
import { cn } from "@/lib/utils";
import { AUTO, DETACHED, defaultItem, editKindOrNumber, pointsError, selectItem, type WorkDraft } from "@/lib/workForm";
import { KINDS, STATUSES, type Assignment, type Grading, type GradingGroup, type GradingItemSummary, type Kind, type Status } from "@/lib/types";

export default function AssignmentForm({
  subjectId, assignment, itemId, onClose, onSaved, onSubmitted,
}: {
  subjectId: number;
  assignment?: Assignment;
  /** Element the new work is created for (an empty slot of «Оцінювання»). */
  itemId?: string;
  onClose: () => void;
  onSaved: () => void;
  /** The work was just handed in and has no points yet. */
  onSubmitted: (work: Assignment, undo: boolean) => void;
}) {
  const dl = assignment?.deadlineAt ? isoToKyiv(assignment.deadlineAt) : { date: "", time: "" };
  const [draft, setDraft] = useState<WorkDraft>(() => ({
    rsoItem: assignment ? (assignment.rsoItem ?? (assignment.rsoDetached ? DETACHED : AUTO)) : AUTO,
    kind: assignment?.kind ?? "practical",
    number: assignment?.number?.toString() ?? "",
    title: assignment?.title ?? "",
    autoTitle: "",
  }));
  const { rsoItem, kind, number, title } = draft;
  const [description, setDescription] = useState(assignment?.description ?? "");
  const [date, setDate] = useState(dl.date);
  const [time, setTime] = useState(dl.time);
  const [status, setStatus] = useState<Status>(assignment?.status ?? "todo");
  const [points, setPoints] = useState(assignment?.points?.toString() ?? "");
  const [busy, setBusy] = useState(false);
  const topic = useRef<HTMLInputElement>(null);
  const [numberTouched, setNumberTouched] = useState(false);
  // the subject's own elements (its part of a combined grading) and its other works
  const [rso, setRso] = useState<{ items: GradingItemSummary[]; works: Assignment[] } | null>(null);
  const [auto, setAuto] = useState<{ itemId: string; extra: boolean } | null>(null);
  const [grading, setGrading] = useState<Grading | null>(null);
  const [group, setGroup] = useState<GradingGroup | null>(null);
  // a suggested topic like «Лабораторні 1–3» is not a request to create several works
  const range = assignment || title === draft.autoTitle ? ({ status: "none" } as const) : parseRange(title);
  // existing works of the subject, loaded when the «ПР 1-5» preview opens
  const [bulkWorks, setBulkWorks] = useState<Assignment[] | null>(null);
  const openBulk = () => api.listAssignments(subjectId).then(setBulkWorks, (e) => toast.error(errorMessage(e)));

  async function createBulk(bulkKind: Kind, entries: BulkResult[]) {
    setBusy(true);
    try {
      const n = await api.createWorksBulk({
        subjectId, kind: bulkKind, status, description,
        deadlineAt: date ? kyivToIso(date, time || "23:59") : null,
        entries: entries.map(({ name, number, title, maxPoints }) => ({ itemId: crypto.randomUUID(), name, number, title, maxPoints })),
      });
      gradingChanged.emit();
      toast.success(t("bulk.created", { count: formatCount(n, "worksAcc") }));
      onSaved();
    } catch (err) {
      toast.error(errorMessage(err));
      setBusy(false);
    }
  }
  // New work without an element: the first free number of this kind (numbers count per kind in a subject).
  const bound = rsoItem !== AUTO && rsoItem !== DETACHED;
  useEffect(() => {
    if (assignment || numberTouched || bound) return;
    let live = true;
    api.nextWorkNumber(subjectId, kind).then((n) => live && setDraft((d) => ({ ...d, number: String(n) }))).catch(() => {});
    return () => { live = false; };
  }, [assignment, numberTouched, bound, subjectId, kind]);
  useEffect(() => {
    let live = true;
    Promise.all([api.getGradingSummary(subjectId), api.listAssignments(subjectId)]).then(([summary, all]) => {
      if (!live || !summary) return;
      const works = all.filter((w) => w.id !== assignment?.id);
      setRso({ items: summary.items, works });
      if (assignment) return;
      const start = summary.items.find((i) => i.id === itemId) ?? defaultItem(summary.items);
      if (start) setDraft((d) => selectItem(d, start.id, summary.items, works));
    }, () => {});
    return () => { live = false; };
  }, [subjectId, assignment, itemId]);
  useEffect(() => {
    setAuto(null);
    if (rsoItem !== AUTO || !rso?.items.length) return;
    let live = true;
    api.matchRsoItem(subjectId, kind, number === "" ? null : Number(number), assignment?.id ?? null)
      .then((m) => live && setAuto(m), () => {});
    return () => { live = false; };
  }, [rsoItem, rso, subjectId, kind, number, assignment]);
  useEffect(() => {
    api.getGrading(subjectId).then(setGrading).catch(() => setGrading(null));
    api.getGradingGroup(subjectId).then(setGroup).catch(() => setGroup(null));
  }, [subjectId]);

  useEffect(() => {
    if (draft.autoTitle && document.activeElement === topic.current) topic.current?.select();
  }, [draft.autoTitle]);

  const items = rso?.items ?? [];
  const selected = items.find((i) => i.id === rsoItem);
  const matched = rsoItem === AUTO ? items.find((i) => i.id === auto?.itemId) : undefined;
  const target = selected ?? matched;
  const full = selected
    ? selected.slots.filter((s) => s.assignmentId !== null && s.assignmentId !== assignment?.id).length >= selected.count
    : !!auto?.extra;
  // an untouched old value is not held against an edit of something else
  const unchanged = !!assignment && points === (assignment.points?.toString() ?? "") && rsoItem === (assignment.rsoItem ?? (assignment.rsoDetached ? DETACHED : AUTO));
  const problem = unchanged ? null : pointsError(points, target?.maxPoints ?? null);

  async function submit() {
    setBusy(true);
    const input = {
      subjectId, kind, status,
      number: number === "" ? null : Number(number),
      title: title.trim(),
      description,
      deadlineAt: date ? kyivToIso(date, time || "23:59") : null,
      points: points === "" ? null : Number(points),
      rsoItem: rsoItem === AUTO || rsoItem === DETACHED ? null : rsoItem,
      rsoDetached: rsoItem === DETACHED,
    };
    try {
      const saved = assignment ? await api.updateAssignment(assignment.id, input) : await api.createAssignment(input);
      gradingChanged.emit();
      toast.success(t("common.saved"));
      onSaved();
      if (becameSubmitted(assignment?.status ?? null, status)) {
        // with the points already typed there is nothing to ask; a new work has nothing to go back to
        if (input.points === null) onSubmitted(saved, !!assignment);
        else if (assignment) offerSubmitUndo(saved.id);
      }
    } catch (err) {
      toast.error(errorMessage(err));
      setBusy(false);
    }
  }

  if (bulkWorks && range.status === "ok") {
    const filled = date || description.trim() || status !== "todo";
    return (
      <BulkDialog
        prefix={range.prefix} numbers={range.numbers} mode="works"
        kinds={KINDS} kindLabel={(k) => t(`assignments.kinds.${k}`)}
        initialKind={kindFromPrefix(range.prefix) ?? kind}
        defaultMax={Number(points) > 0 ? Number(points) : 5}
        works={bulkWorks} items={grading?.items ?? (group ? [] : null)} busy={busy}
        limit={group?.parts.find((p) => p.subjectId === subjectId)?.maxPoints}
        note={[grading || group ? t("bulk.worksNote") : t("bulk.newRsoNote"), filled ? t("bulk.formNote") : ""].filter(Boolean).join(" ")}
        onCreate={createBulk} onClose={() => setBulkWorks(null)}
      />
    );
  }

  return (
    <FormDialog
      title={assignment ? t("assignments.editTitle") : t("assignments.newTitle")}
      onClose={onClose} onSubmit={submit} busy={busy} canSubmit={!problem}
    >
      {(items.length > 0 || rsoItem === DETACHED) && (
        <FormField label={t("grading.itemOfWork")}>
          <Select value={rsoItem} onValueChange={(v) => setDraft((d) => selectItem(d, v, items, rso?.works ?? []))}>
            <SelectTrigger className="w-full min-w-0 [&>span]:truncate"><SelectValue /></SelectTrigger>
            <SelectContent className="max-w-[min(24rem,90vw)]">
              {items.map((it) => <SelectItem key={it.id} value={it.id}>{it.name}</SelectItem>)}
              <SelectItem value={AUTO}>{t("grading.itemAuto")}</SelectItem>
              <SelectItem value={DETACHED}>{t("grading.itemUnbound")}</SelectItem>
            </SelectContent>
          </Select>
          {rsoItem === AUTO && items.length > 0 && !full && (
            <p className={cn("text-xs", matched ? "text-muted-foreground" : "text-warning")}>
              {matched ? t("grading.itemMatched", { name: matched.name }) : t("grading.itemUnmatched")}
            </p>
          )}
          {full && target && <p className="text-xs text-warning">{t("grading.itemFull", { name: target.name })}</p>}
        </FormField>
      )}
      <div className="grid grid-cols-[minmax(0,1fr)_6rem] gap-3">
        <FormField label={t("assignments.kind")}>
          <Select value={kind} onValueChange={(v) => setDraft((d) => editKindOrNumber(d, { kind: v as Kind }, !assignment))}>
            <SelectTrigger className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>
              {KINDS.map((k) => <SelectItem key={k} value={k}>{t(`assignments.kinds.${k}`)}</SelectItem>)}
            </SelectContent>
          </Select>
        </FormField>
        <FormField label={t("assignments.number")} htmlFor="a-num">
          <Input id="a-num" type="number" min={1} value={number} onChange={(e) => { setNumberTouched(true); setDraft((d) => editKindOrNumber(d, { number: e.target.value }, !assignment)); }} />
        </FormField>
      </div>
      <FormField label={t("assignments.topic")} hint={t("common.optional")} htmlFor="a-topic">
        <Input
          id="a-topic" ref={topic} autoFocus value={title} onChange={(e) => setDraft((d) => ({ ...d, title: e.target.value }))}
          // typing over a suggested topic replaces it
          onFocus={(e) => { if (draft.autoTitle && title === draft.autoTitle) e.target.select(); }}
          placeholder={assignment ? undefined : t("assignments.topicPlaceholder")}
          // with a template, Enter opens the preview instead of saving one work called «ПР 1-5»
          onKeyDown={(e) => { if (e.key === "Enter" && range.status !== "none") { e.preventDefault(); if (range.status === "ok") openBulk(); } }}
        />
      </FormField>
      <BulkTrigger range={range} onOpen={openBulk} />
      <FormField label={t("assignments.description")} hint={t("common.optional")} htmlFor="a-desc">
        <Textarea id="a-desc" rows={4} value={description} onChange={(e) => setDescription(e.target.value)} />
      </FormField>
      <div className="grid grid-cols-2 gap-3 [&>*]:min-w-0">
        <FormField label={t("assignments.deadline")} hint={t("common.optional")} htmlFor="a-date">
          <Input id="a-date" type="date" value={date} onChange={(e) => setDate(e.target.value)} />
        </FormField>
        <FormField label={t("deadlines.time")} htmlFor="a-time">
          <Input id="a-time" type="time" value={time} disabled={!date} onChange={(e) => setTime(e.target.value)} />
        </FormField>
      </div>
      <div className="grid grid-cols-[minmax(0,1fr)_6rem] items-start gap-3">
        <FormField label={t("assignments.status")}>
          <Select value={status} onValueChange={(v) => setStatus(v as Status)} disabled={assignment?.status === "submitted"}>
            <SelectTrigger className="w-full" title={assignment?.status === "submitted" ? t("assignments.statusFinal") : undefined}><SelectValue /></SelectTrigger>
            <SelectContent>
              {STATUSES.map((s) => {
                const Icon = STATUS_STYLE[s].icon;
                return (
                  <SelectItem key={s} value={s} disabled={!!assignment && !canMoveTo(assignment.status, s)}>
                    <Icon className="text-muted-foreground" /> {t(`assignments.statuses.${s}`)}
                  </SelectItem>
                );
              })}
            </SelectContent>
          </Select>
        </FormField>
        <FormField label={t("assignments.points")} htmlFor="a-points">
          <Input
            id="a-points" type="number" min={0} step={0.5} value={points} aria-invalid={!!problem}
            onChange={(e) => setPoints(e.target.value)}
          />
          {target && <p className="text-xs tabular-nums text-muted-foreground">{t("grading.maxOne", { max: formatNumber(target.maxPoints) })}</p>}
        </FormField>
      </div>
      {problem && (
        <p role="alert" className="-mt-2 text-right text-xs text-destructive">
          {problem === "over" ? t("grading.pointsOver", { max: formatNumber(target!.maxPoints) }) : t("grading.pointsNegative")}
        </p>
      )}
    </FormDialog>
  );
}
