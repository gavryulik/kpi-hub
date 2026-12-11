import { ArrowUpDown } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import FormDialog from "@/components/app/FormDialog";
import FormField from "@/components/app/FormField";
import NumberField from "@/components/app/NumberField";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { formatNumber, t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { subjectFill } from "@/lib/color";
import { maximaProblem, orderParts, otherMax, suggestGroupName } from "@/lib/combined";
import { gradingChanged } from "@/lib/events";
import { useSubjects } from "@/lib/subjects";
import type { ControlType, GradingGroup, Subject } from "@/lib/types";
import { cn } from "@/lib/utils";

/** Wizard: choose the second subject, split the 100 points, set the shared rules. */
export default function MergeDialog({
  subject, group, onClose,
}: { subject: Subject; group: GradingGroup | null; onClose: () => void }) {
  const { subjects, stats, byId } = useSubjects();
  const free = subjects.filter((s) => s.id !== subject.id && !stats[s.id]?.group);

  const [ids, setIds] = useState<number[]>(group ? group.parts.map((p) => p.subjectId) : []);
  const [maxima, setMaxima] = useState<(number | null)[]>(group ? group.parts.map((p) => p.maxPoints) : [null, null]);
  const [name, setName] = useState(group?.name ?? "");
  const [control, setControl] = useState<ControlType>(group?.controlType ?? "credit");
  const [admission, setAdmission] = useState(group ? group.admissionThreshold !== null : false);
  const [threshold, setThreshold] = useState<number | null>(group?.admissionThreshold ?? null);
  const [bonusCap, setBonusCap] = useState<number | null>(group?.bonusCap ?? 10);
  const [creditWork, setCreditWork] = useState(group?.creditWork ?? true);
  const [busy, setBusy] = useState(false);

  const parts = ids.map((id) => byId(id));
  const problem = maximaProblem(maxima[0], maxima[1]);
  const ready = ids.length === 2 && !problem && name.trim() !== "" && bonusCap !== null && (control === "credit" || !admission || threshold !== null);

  function pickPartner(id: number) {
    const [a, b] = orderParts(subject, byId(id)!);
    setIds([a.id, b.id]);
    setName(suggestGroupName(a, b));
  }

  function setMax(i: number, v: number | null) {
    const next = [...maxima];
    next[i] = v;
    // the other part follows while it still completes the hundred
    const other = 1 - i;
    if (maxima[other] === null || maxima[other] === otherMax(maxima[i])) next[other] = otherMax(v);
    setMaxima(next);
  }

  async function submit() {
    setBusy(true);
    try {
      await api.saveGradingGroup({
        name: name.trim(),
        controlType: control,
        admissionThreshold: admission ? threshold : null,
        bonusCap: bonusCap!,
        creditWork: control === "credit" && creditWork,
        parts: ids.map((subjectId, i) => ({ subjectId, maxPoints: maxima[i]! })),
      });
      gradingChanged.emit();
      toast.success(t(group ? "common.saved" : "combined.merged"));
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
      setBusy(false);
    }
  }

  return (
    <FormDialog
      title={t(group ? "combined.settingsTitle" : "combined.mergeTitle")}
      description={group ? undefined : t("combined.mergeHint", { name: subject.name })}
      onClose={onClose} onSubmit={submit} busy={busy} canSubmit={ready}
      submitLabel={group ? undefined : t("combined.merge")}
    >
      {!group && (
        <FormField label={t("combined.partner")}>
          {free.length === 0 ? (
            <p className="text-sm text-muted-foreground">{t("combined.noPartner")}</p>
          ) : (
            <Select value={String(ids.find((id) => id !== subject.id) ?? "")} onValueChange={(v) => pickPartner(Number(v))}>
              <SelectTrigger className="w-full"><SelectValue placeholder={t("combined.partnerPlaceholder")} /></SelectTrigger>
              <SelectContent>
                {free.map((s) => (
                  <SelectItem key={s.id} value={String(s.id)}>
                    <span className="size-2 shrink-0 rounded-[2px]" style={{ background: subjectFill(s.color) }} /> {s.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
        </FormField>
      )}

      {ids.length === 2 && (
        <>
          {/* the column must be able to shrink, or a long subject name pushes the fields out */}
          <div className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-2">
            {parts.map((p, i) => (
              <div key={ids[i]} className="flex items-center gap-3">
                <span className="min-w-0 flex-1">
                  <span className="block text-xs text-muted-foreground">{t("combined.part", { n: i + 1 })}</span>
                  <span className="line-clamp-2 text-sm font-medium break-words">{p?.name}</span>
                </span>
                <NumberField
                  className="w-20 shrink-0" min={0} max={100} step={0.5}
                  aria-label={t("combined.partMax", { n: i + 1 })} value={maxima[i]} onChange={(v) => setMax(i, v)}
                />
              </div>
            ))}
            <div className="flex items-center justify-between gap-3">
              <Button
                type="button" variant="ghost" size="sm"
                onClick={() => { setIds([ids[1], ids[0]]); setMaxima([maxima[1], maxima[0]]); }}
              >
                <ArrowUpDown /> {t("combined.swap")}
              </Button>
              <span className={cn("text-sm tabular-nums", problem ? "text-warning" : "text-success")}>
                {t("combined.maximaSum", { sum: formatNumber((maxima[0] ?? 0) + (maxima[1] ?? 0)) })}
              </span>
            </div>
          </div>

          <FormField label={t("combined.name")} htmlFor="g-name">
            <Input id="g-name" value={name} onChange={(e) => setName(e.target.value)} />
          </FormField>

          <div className="grid grid-cols-[minmax(0,1fr)_7rem] items-end gap-3">
            <FormField label={t("grading.control.title")}>
              <Tabs value={control} onValueChange={(v) => setControl(v as ControlType)}>
                <TabsList>
                  <TabsTrigger value="credit">{t("grading.control.credit")}</TabsTrigger>
                  <TabsTrigger value="exam">{t("grading.control.exam")}</TabsTrigger>
                </TabsList>
              </Tabs>
            </FormField>
            <FormField label={t("combined.bonusCap")}>
              <NumberField aria-label={t("combined.bonusCap")} min={0} max={100} step={0.5} value={bonusCap} onChange={setBonusCap} />
            </FormField>
          </div>

          <div className="grid gap-3">
            {control === "exam" && (
              <div className="flex flex-wrap items-center gap-2.5">
                <Switch id="g-adm" checked={admission} onCheckedChange={setAdmission} />
                <Label htmlFor="g-adm" className="font-normal">{t("combined.hasAdmission")}</Label>
                {admission && (
                  <NumberField
                    className="w-24" min={0} max={100} step={0.5}
                    aria-label={t("grading.editor.thresholdValue")} placeholder={t("grading.editor.thresholdValue")}
                    value={threshold} onChange={setThreshold}
                  />
                )}
              </div>
            )}
            {control === "credit" && (
              <div className="flex items-center gap-2.5">
                <Switch id="g-credit-work" checked={creditWork} onCheckedChange={setCreditWork} />
                <Label htmlFor="g-credit-work" className="font-normal">{t("combined.creditWork")}</Label>
              </div>
            )}
          </div>
        </>
      )}
    </FormDialog>
  );
}
