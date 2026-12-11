import { FileUp } from "lucide-react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { useChoice, useConfirm } from "@/components/app/ConfirmProvider";
import FormField from "@/components/app/FormField";
import RsoBundleImport from "@/components/app/RsoBundleImport";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { formatCount, formatNumber, t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { gradingChanged } from "@/lib/events";
import { describeAffected, orphanDecision } from "@/lib/grading";
import { useSubjects } from "@/lib/subjects";
import type { GradingGroup, OrphanAction, RsoPackage, RsoPreview, RsoTarget, Subject } from "@/lib/types";

/** What will be created: the form of control, the elements, the shared rules. */
function Preview({ pack }: { pack: RsoPackage }) {
  const combined = pack.parts.length > 1;
  return (
    <div className="grid min-w-0 gap-2 rounded-lg border bg-card p-3 text-sm">
      <div className="text-[13px] font-medium text-muted-foreground">{t("rso.previewTitle")}</div>
      {pack.title && <p className="break-words font-medium">{pack.title}</p>}
      <p>{t("syllabus.controlType", { type: t(pack.controlType === "credit" ? "grading.control.credit" : "grading.control.exam") })}</p>
      {pack.yearly && <p>{t("rso.yearlyPreview")}</p>}
      {pack.parts.map((part, n) => (
        <div key={n} className="min-w-0">
          {combined && (
            <p className="mt-1 break-words text-[13px] font-medium text-muted-foreground">
              {t("rso.part", { n: n + 1, title: part.title, max: formatCount(part.maxPoints, "pointsGen") })}
            </p>
          )}
          <ul className="space-y-1">
            {part.items.map((it) => (
              <li key={it.id} className="flex justify-between gap-3">
                <span className="min-w-0 truncate" title={it.name}>
                  {it.name}
                  {pack.yearly && it.semester && <span className="ml-1.5 text-xs text-muted-foreground">{t("grading.yearly.half", { n: it.semester })}</span>}
                </span>
                <span className="shrink-0 tabular-nums text-muted-foreground">
                  {t("syllabus.previewItem", {
                    name: t(`grading.kinds.${it.kind}`), count: it.count, max: formatNumber(it.maxPoints), total: formatNumber(it.count * it.maxPoints),
                  })}
                </span>
              </li>
            ))}
          </ul>
        </div>
      ))}
      {pack.admissionThreshold !== null && <p>{t("rso.threshold", { value: formatNumber(pack.admissionThreshold) })}</p>}
      {combined && <p>{t("rso.bonusCap", { max: formatNumber(pack.bonusCap) })}</p>}
      <p className="text-muted-foreground">
        {t("rso.scale")}: {pack.scale.map((b) => `${b.grade} ≥ ${formatNumber(b.min)}`).join(", ")}
      </p>
    </div>
  );
}

/** «Імпортувати РСО»: paste a code or choose a file → check → preview → apply. */
export default function RsoImportDialog({
  subject, group, hasData, onClose,
}: {
  subject: Subject;
  group: GradingGroup | null;
  /** The subject already has rules or works. */
  hasData: boolean;
  onClose: () => void;
}) {
  const confirm = useConfirm();
  const choose = useChoice();
  const { subjects, stats } = useSubjects();
  const [text, setText] = useState("");
  const [preview, setPreview] = useState<RsoPreview | null>(null);
  // in a pair already: the partner and the order are what they are
  const [partnerId, setPartnerId] = useState<number | null>(group?.parts.find((p) => p.subjectId !== subject.id)?.subjectId ?? null);
  const [position, setPosition] = useState(Math.max(0, group?.parts.findIndex((p) => p.subjectId === subject.id) ?? 0));
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!text.trim()) return setPreview(null);
    const id = setTimeout(() => api.parseRso(text).then(setPreview).catch((e) => toast.error(errorMessage(e))), 250);
    return () => clearTimeout(id);
  }, [text]);

  async function pickFile() {
    try {
      const picked = await api.pickRsoFile();
      if (picked) { setText(picked.text); setPreview(picked.preview); }
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  const pack = preview?.package ?? null;
  const entries = preview?.entries ?? [];
  const bundle = entries.length > 0;
  const combined = (pack?.parts.length ?? 0) > 1;
  const partners = subjects.filter((s) => s.id !== subject.id && (group ? s.id === partnerId : !stats[s.id]?.group));

  async function apply() {
    if (!pack) return;
    const target: RsoTarget = { subjectId: subject.id, partnerId: combined ? partnerId : null, position: combined ? position : 0 };
    const partner = combined && partnerId !== null ? stats[partnerId] : undefined;
    setBusy(true);
    try {
      if (hasData || partner?.rso || (partner?.works.total ?? 0) > 0) {
        const ok = await confirm({ title: t("rso.replaceTitle"), description: t("rso.replaceHint"), confirmLabel: t("syllabus.replace") });
        if (!ok) return setBusy(false);
      }
      let orphans: OrphanAction | null = null;
      const affected = await api.rsoImportChanges(text, target);
      if (affected.length > 0) {
        orphans = orphanDecision(await choose({ ...describeAffected(affected), destructive: true }));
        if (!orphans) return setBusy(false);
      }
      const created = await api.applyRso(text, target, orphans);
      gradingChanged.emit();
      toast.success(t("rso.applied"), {
        description: created > 0 ? t("grading.worksCreated", { count: formatCount(created, "worksAcc") }) : undefined,
      });
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
      setBusy(false);
    }
  }

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="max-h-[92vh] grid-cols-[minmax(0,1fr)] overflow-y-auto sm:max-w-xl" aria-describedby={undefined}>
        <DialogHeader>
          <DialogTitle>{t("rso.import")}</DialogTitle>
          <p className="text-sm text-muted-foreground">{t("rso.importHint")}</p>
        </DialogHeader>
        <Textarea
          autoFocus rows={4} className="max-h-40 break-all font-mono text-xs" placeholder={t("rso.placeholder")}
          value={text} onChange={(e) => setText(e.target.value)}
        />
        <Button variant="outline" size="sm" className="justify-self-start" onClick={pickFile}><FileUp /> {t("rso.pickFile")}</Button>
        {preview && preview.errors.length > 0 && (
          <ul className="list-disc space-y-1 rounded-lg border border-destructive/40 bg-destructive/5 p-3 pl-8 text-sm text-destructive" role="alert">
            {preview.errors.map((m) => <li key={m}>{m}</li>)}
          </ul>
        )}
        {pack && <Preview pack={pack} />}
        {preview?.warnings.map((m) => <p key={m} className="text-sm text-warning">{m}</p>)}
        {pack && combined && (
          <div className="grid min-w-0 gap-3 sm:grid-cols-2">
            <FormField label={t("rso.partner")}>
              <Select value={partnerId?.toString() ?? ""} onValueChange={(v) => setPartnerId(Number(v))} disabled={!!group}>
                <SelectTrigger className="w-full min-w-0"><SelectValue placeholder={t("rso.partnerPlaceholder")} /></SelectTrigger>
                <SelectContent>
                  {partners.map((s) => <SelectItem key={s.id} value={s.id.toString()}>{s.name}</SelectItem>)}
                </SelectContent>
              </Select>
            </FormField>
            <FormField label={t("rso.thisIs")}>
              <Select value={position.toString()} onValueChange={(v) => setPosition(Number(v))}>
                <SelectTrigger className="w-full min-w-0"><SelectValue /></SelectTrigger>
                <SelectContent>
                  {pack.parts.map((p, n) => (
                    <SelectItem key={n} value={n.toString()}>{t("rso.partOption", { n: n + 1, title: p.title })}</SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </FormField>
          </div>
        )}
        {bundle ? (
          <RsoBundleImport text={text} entries={entries} onClose={onClose} />
        ) : (
          <DialogFooter>
            <Button variant="outline" onClick={onClose}>{t("common.cancel")}</Button>
            <Button onClick={apply} disabled={!pack || busy || (combined && partnerId === null)}>{t("rso.apply")}</Button>
          </DialogFooter>
        )}
      </DialogContent>
    </Dialog>
  );
}
