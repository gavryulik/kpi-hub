import { Plus, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import BulkDialog, { type BulkResult } from "@/components/app/BulkDialog";
import BulkTrigger from "@/components/app/BulkTrigger";
import { useChoice, useConfirm } from "@/components/app/ConfirmProvider";
import FormField from "@/components/app/FormField";
import NumberField from "@/components/app/NumberField";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { formatCount, formatNumber, t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { kindFromPrefix, parseRange } from "@/lib/bulk";
import { gradingChanged } from "@/lib/events";
import { defaultThreshold as autoThreshold, deleteRsoDialog, describeAffected, halfSums, orphanDecision, kindsFor, sortedScale, sumMax, withYearly } from "@/lib/grading";
import {
  type BonusMode, type ControlType, type GradeBand, type Grading, type GradingItem, type GradingKind, type OrphanAction, type Problems,
} from "@/lib/types";
import { cn } from "@/lib/utils";

const emptyItem = (kind: GradingKind = "practical", semester: 1 | 2 | null = null): GradingItem => ({
  id: crypto.randomUUID(), name: "", kind, count: 1, maxPoints: 5, bonusMode: "inside", semester,
});

/** Create or edit a subject's РСО: items, admission threshold, grade scale. Saved as data. */
export default function GradingEditor({
  subjectId, subjectName, initial, part, onClose,
}: {
  subjectId: number;
  subjectName: string;
  initial: Grading | null;
  /** Editing one part of a combined grading: only the items, against the part's maximum. */
  part?: { number: number; max: number; controlType: ControlType; groupName: string };
  onClose: () => void;
}) {
  const confirm = useConfirm();
  const choose = useChoice();
  const [draft, setDraft] = useState<Grading | null>(initial);
  const [problems, setProblems] = useState<Problems>({ errors: [], warnings: [], createdWorks: 0 });
  const [busy, setBusy] = useState(false);
  // id of the row whose «ПР 1-5» preview is open
  const [bulkRow, setBulkRow] = useState<string | null>(null);

  // New РСО: KPI scale from the backend and one blank item to start from.
  useEffect(() => {
    if (draft) return;
    api.defaultGradingScale().then((scale) =>
      setDraft({ controlType: part?.controlType ?? "exam", items: [emptyItem()], admissionThreshold: null, scale, source: "manual" }),
    );
  }, [draft, part]);

  // What gets validated and saved: scale sorted from the top, whatever order it was typed in.
  const prepared = useMemo(
    () => (draft ? { ...draft, scale: sortedScale(draft.scale) } : null),
    [draft],
  );

  useEffect(() => {
    if (!prepared) return;
    const id = setTimeout(() => api.checkGrading(prepared, subjectId).then(setProblems).catch(() => {}), 200);
    return () => clearTimeout(id);
  }, [prepared, subjectId]);

  if (!draft || !prepared) return null;

  const patch = (p: Partial<Grading>) => setDraft({ ...draft, ...p });
  const setItem = (id: string, p: Partial<GradingItem>) =>
    patch({ items: draft.items.map((it) => (it.id === id ? { ...it, ...p } : it)) });
  const setBand = (i: number, p: Partial<GradeBand>) =>
    patch({ scale: draft.scale.map((b, k) => (k === i ? { ...b, ...p } : b)) });

  /** A credit has no exam element: switching to it removes one, after asking. */
  async function changeControl(next: ControlType) {
    if (next === draft!.controlType) return;
    const exams = draft!.items.filter((i) => i.kind === "exam");
    if (next === "credit" && exams.length > 0) {
      const ok = await confirm({
        title: t("grading.control.removeExamTitle"),
        description: t("grading.control.removeExamText", { names: exams.map((e) => `«${e.name || t("grading.kinds.exam")}»`).join(", ") }),
        confirmLabel: t("grading.control.removeExam"),
        destructive: true,
      });
      if (!ok) return;
      patch({ controlType: next, items: draft!.items.filter((i) => i.kind !== "exam") });
      return;
    }
    patch({ controlType: next });
  }

  // in a combined grading every bonus is on top (the group's cap), so none of them is in the part's sum
  const sum = sumMax(part ? draft.items.map((i) => ({ ...i, bonusMode: "over" as const })) : draft.items);
  const target = part?.max ?? 100;
  const control = part?.controlType ?? draft.controlType;
  // an item with count > 1 named «Лабораторні 1–3» is already what it says, not a template
  const rangeOf = (it: GradingItem) => (it.count === 1 ? parseRange(it.name) : ({ status: "none" } as const));
  const template = draft.items.find((it) => it.id === bulkRow);
  const templateRange = template ? rangeOf(template) : null;

  /** The template row is replaced by its elements; they are saved with the rest of the РСО. */
  function addBulk(kind: GradingKind, entries: BulkResult[]) {
    const semester = template?.semester ?? null;
    const added = entries.map((e) => ({ id: crypto.randomUUID(), name: e.name, kind, count: 1, maxPoints: e.maxPoints, bonusMode: "inside" as const, semester }));
    patch({ items: draft!.items.flatMap((it) => (it.id === bulkRow ? added : [it])) });
    setBulkRow(null);
    toast.success(t("bulk.added", { count: formatCount(added.length, "elements") }));
  }
  const defaultThreshold = autoThreshold(draft.items);

  async function save() {
    setBusy(true);
    try {
      // Removing an item or lowering its count must not silently strand its works: ask first.
      let orphans: OrphanAction | null = null;
      const affected = initial ? await api.gradingChanges(subjectId, prepared!) : [];
      if (affected.length > 0) {
        orphans = orphanDecision(await choose({ ...describeAffected(affected), destructive: true }));
        if (!orphans) return setBusy(false);
      }
      const { createdWorks } = await api.saveGrading(subjectId, prepared!, orphans);
      gradingChanged.emit();
      toast.success(t("grading.saved"), {
        description: createdWorks > 0 ? t("grading.worksCreated", { count: formatCount(createdWorks, "worksAcc") }) : undefined,
      });
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
      setBusy(false);
    }
  }

  async function remove() {
    try {
      // everything the saved rules hold is at stake
      const affected = await api.gradingChanges(subjectId, { ...initial!, items: [] });
      const choice = await choose({ ...deleteRsoDialog(subjectName, affected), destructive: true });
      if (choice === "cancel") return;
      await api.clearGrading(subjectId, affected.length > 0 ? orphanDecision(choice) : null);
      gradingChanged.emit();
      toast.success(t("common.deleted"));
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-3xl" aria-describedby={undefined}>
        <DialogHeader>
          <DialogTitle>{part ? t("combined.editorTitle", { n: part.number }) : t("grading.editTitle")}</DialogTitle>
        </DialogHeader>

        {part ? (
          <p className="rounded-lg bg-muted px-3 py-2 text-xs text-muted-foreground">
            <span className="font-medium text-foreground">{t("combined.badge", { name: part.groupName })}.</span>{" "}
            {t("combined.editorHint", { max: formatCount(part.max, "pointsGen") })}
          </p>
        ) : (
          <section className="grid gap-2">
            <h3 className="text-[13px] font-medium text-muted-foreground">{t("grading.control.title")}</h3>
            <Tabs value={draft.controlType} onValueChange={(v) => changeControl(v as ControlType)}>
              <TabsList>
                <TabsTrigger value="exam">{t("grading.control.exam")}</TabsTrigger>
                <TabsTrigger value="credit">{t("grading.control.credit")}</TabsTrigger>
              </TabsList>
            </Tabs>
            <p className="text-xs text-muted-foreground">
              {draft.controlType === "credit" ? t("grading.control.creditHint") : t("grading.control.examHint")}
            </p>
            <div className="mt-1 flex items-start gap-2.5">
              <Switch id="yearly" checked={!!draft.yearly} onCheckedChange={(on) => setDraft(withYearly(draft, on))} />
              <label htmlFor="yearly" className="grid gap-0.5 text-sm">
                {t("grading.yearly.label")}
                <span className="text-xs text-muted-foreground">{t("grading.yearly.hint")}</span>
              </label>
            </div>
          </section>
        )}

        <section className="grid gap-2">
          <h3 className="text-[13px] font-medium text-muted-foreground">{t("grading.editor.items")}</h3>
          <div className="hidden grid-cols-[minmax(0,1fr)_11rem_4.5rem_5.5rem_3.5rem_2rem] gap-2 px-1 text-xs text-muted-foreground sm:grid">
            <span>{t("grading.editor.name")}</span><span>{t("grading.editor.kind")}</span>
            <span>{t("grading.editor.count")}</span><span>{t("grading.editor.max")}</span>
            <span className="text-right">{t("grading.editor.total")}</span><span />
          </div>
          {draft.items.map((it) => (
            <div key={it.id} className="grid gap-1.5">
              <div className="grid grid-cols-[minmax(0,1fr)_11rem_4.5rem_5.5rem_3.5rem_2rem] items-center gap-2">
                <Input
                  aria-label={t("grading.editor.name")} placeholder={t("grading.editor.namePlaceholder")}
                  value={it.name} onChange={(e) => setItem(it.id, { name: e.target.value })}
                />
                <Select value={it.kind} onValueChange={(v) => setItem(it.id, { kind: v as GradingKind })}>
                  <SelectTrigger className="w-full" aria-label={t("grading.editor.kind")}><SelectValue /></SelectTrigger>
                  <SelectContent>
                    {kindsFor(control).map((k) => <SelectItem key={k} value={k}>{t(`grading.kinds.${k}`)}</SelectItem>)}
                  </SelectContent>
                </Select>
                <NumberField
                  aria-label={t("grading.editor.count")} min={1} max={100} step={1}
                  value={it.count} onChange={(v) => setItem(it.id, { count: v ?? 0 })}
                />
                <NumberField
                  aria-label={t("grading.editor.max")} min={0} step={0.5}
                  value={it.maxPoints} onChange={(v) => setItem(it.id, { maxPoints: v ?? 0 })}
                />
                <span className="text-right text-sm tabular-nums text-muted-foreground">
                  {formatNumber(it.count * it.maxPoints)}
                </span>
                <Button
                  variant="ghost" size="icon-sm" aria-label={t("grading.editor.removeItem")}
                  onClick={() => patch({ items: draft.items.filter((x) => x.id !== it.id) })}
                >
                  <Trash2 className="text-muted-foreground" />
                </Button>
              </div>
              {draft.yearly && !part && (
                <div className="flex flex-wrap items-center gap-x-3 gap-y-1 pl-1">
                  <Tabs value={String(it.semester ?? "")} onValueChange={(v) => setItem(it.id, { semester: Number(v) as 1 | 2 })}>
                    <TabsList aria-label={t("grading.yearly.semester")}>
                      <TabsTrigger value="1">{t("grading.yearly.half", { n: 1 })}</TabsTrigger>
                      <TabsTrigger value="2">{t("grading.yearly.half", { n: 2 })}</TabsTrigger>
                    </TabsList>
                  </Tabs>
                </div>
              )}
              {it.kind === "bonus" && !part && (
                <div className="flex flex-wrap items-center gap-x-3 gap-y-1 pl-1">
                  <Tabs value={it.bonusMode} onValueChange={(v) => setItem(it.id, { bonusMode: v as BonusMode })}>
                    <TabsList aria-label={t("grading.bonusMode.label")}>
                      <TabsTrigger value="inside">{t("grading.bonusMode.inside")}</TabsTrigger>
                      <TabsTrigger value="over">{t("grading.bonusMode.over")}</TabsTrigger>
                    </TabsList>
                  </Tabs>
                  <span className="min-w-0 flex-1 text-xs text-muted-foreground">{t("grading.bonusMode.hint")}</span>
                </div>
              )}
              <BulkTrigger range={rangeOf(it)} onOpen={() => setBulkRow(it.id)} />
            </div>
          ))}
          <div className="flex items-center justify-between gap-3">
            <Button
              variant="outline" size="sm"
              onClick={() => patch({ items: [...draft.items, emptyItem("practical", draft.yearly ? (draft.items[draft.items.length - 1]?.semester ?? 1) : null)] })}
            >
              <Plus /> {t("grading.editor.addItem")}
            </Button>
            <span
              className={cn(
                "text-sm tabular-nums",
                Math.abs(sum - target) < 1e-9 ? "text-success" : "text-warning",
              )}
            >
              {t("grading.editor.sum", { sum: formatNumber(sum), max: formatNumber(target) })}
              {draft.yearly && !part && (
                <span className="ml-2 text-muted-foreground">
                  {t("grading.yearly.sums", { first: formatNumber(halfSums(draft.items)[0]), second: formatNumber(halfSums(draft.items)[1]) })}
                </span>
              )}
            </span>
          </div>
          <p className="text-xs text-muted-foreground">{t("grading.editor.splitHint")}</p>
        </section>

        {!part && (
          <>
            {/* admission is for exams; a saved value stays in the draft and comes back with «Екзамен» */}
            {draft.controlType === "exam" && (
              <section className="grid gap-3">
                <h3 className="text-[13px] font-medium text-muted-foreground">{t("grading.editor.threshold")}</h3>
                <div className="flex flex-wrap items-center gap-3">
                  <Switch
                    id="thr-auto" checked={draft.admissionThreshold === null}
                    onCheckedChange={(auto) => patch({ admissionThreshold: auto ? null : Math.round(defaultThreshold * 100) / 100 })}
                  />
                  <label htmlFor="thr-auto" className="text-sm">
                    {t("grading.editor.thresholdAuto", { value: formatNumber(defaultThreshold) })}
                  </label>
                  {draft.admissionThreshold !== null && (
                    <FormField label={t("grading.editor.thresholdValue")}>
                      <NumberField
                        className="w-28" min={0} step={0.5}
                        value={draft.admissionThreshold} onChange={(v) => patch({ admissionThreshold: v ?? 0 })}
                      />
                    </FormField>
                  )}
                </div>
              </section>
            )}

            <section className="grid gap-2">
              <h3 className="text-[13px] font-medium text-muted-foreground">{t("grading.editor.scale")}</h3>
              {draft.scale.map((b, i) => (
                <div key={i} className="flex items-center gap-2">
                  <Input
                    className="w-24" aria-label={t("grading.editor.grade")} value={b.grade}
                    onChange={(e) => setBand(i, { grade: e.target.value })}
                  />
                  <span className="text-sm text-muted-foreground">{t("grading.editor.from")}</span>
                  <NumberField
                    className="w-24" aria-label={t("grading.editor.from")} min={0} max={100} step={0.5}
                    value={b.min} onChange={(v) => setBand(i, { min: v ?? 0 })}
                  />
                  <Button
                    variant="ghost" size="icon-sm" aria-label={t("grading.editor.removeBand")}
                    onClick={() => patch({ scale: draft.scale.filter((_, k) => k !== i) })}
                  >
                    <Trash2 className="text-muted-foreground" />
                  </Button>
                </div>
              ))}
              <div className="flex gap-2">
                <Button variant="outline" size="sm" onClick={() => patch({ scale: [...draft.scale, { grade: "", min: 0 }] })}>
                  <Plus /> {t("grading.editor.addBand")}
                </Button>
                <Button variant="ghost" size="sm" onClick={() => api.defaultGradingScale().then((scale) => patch({ scale }))}>
                  {t("grading.editor.resetScale")}
                </Button>
              </div>
            </section>
          </>
        )}

        {(problems.errors.length > 0 || problems.warnings.length > 0) && (
          <ul className="grid gap-1 text-sm" role="status">
            {problems.errors.map((m) => <li key={m} className="text-destructive">{m}</li>)}
            {problems.warnings.map((m) => <li key={m} className="text-warning">{m}</li>)}
          </ul>
        )}

        {template && templateRange?.status === "ok" && (
          <BulkDialog
            prefix={templateRange.prefix} numbers={templateRange.numbers} mode="items"
            kinds={kindsFor(control)} kindLabel={(k) => t(`grading.kinds.${k}`)}
            initialKind={kindFromPrefix(templateRange.prefix) ?? template.kind}
            defaultMax={template.maxPoints}
            items={draft.items.filter((x) => x.id !== template.id)}
            limit={target}
            onCreate={addBulk} onClose={() => setBulkRow(null)}
          />
        )}

        <DialogFooter>
          {initial && !part && (
            <Button variant="ghost" className="mr-auto text-destructive" onClick={remove}>
              <Trash2 /> {t("grading.deleteRso")}
            </Button>
          )}
          <Button variant="outline" onClick={onClose}>{t("common.cancel")}</Button>
          <Button onClick={save} disabled={busy || problems.errors.length > 0}>{t("common.save")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
