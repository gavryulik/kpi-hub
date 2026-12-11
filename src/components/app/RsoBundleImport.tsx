import { useEffect, useState } from "react";
import { toast } from "sonner";
import { useChoice } from "@/components/app/ConfirmProvider";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { DialogFooter } from "@/components/ui/dialog";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { formatCount, t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { gradingChanged } from "@/lib/events";
import { describeAffected, orphanDecision } from "@/lib/grading";
import { choicesOf, conflictOf, conflicts, initialRows, retarget, setAll, takenBy, toggle, type BundleRow } from "@/lib/rsoShare";
import { useSubjects } from "@/lib/subjects";
import type { OrphanAction, RsoEntry } from "@/lib/types";

const SKIP = "skip";

/** A set of several subjects: where each goes, which to apply, what gets replaced. */
export default function RsoBundleImport({ text, entries, onClose }: { text: string; entries: RsoEntry[]; onClose: () => void }) {
  const choose = useChoice();
  const { subjects, stats } = useSubjects();
  const [rows, setRows] = useState<BundleRow[] | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setRows(null);
    api.rsoBundleMatches(text)
      .then((matches) => setRows(initialRows(entries, matches, stats)))
      .catch((e) => toast.error(errorMessage(e)));
    // stats are read once: the rows must not reset under the user's hands
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [text, entries]);

  if (!rows) return null;
  // a subject in a combined grading takes a pair, not one subject of a set
  const targets = subjects.filter((s) => !stats[s.id]?.group);
  const chosen = choicesOf(rows);

  async function apply() {
    if (!rows) return;
    let current = rows;
    setBusy(true);
    try {
      const replacing = conflicts(current, stats);
      if (replacing.length > 0) {
        const names = replacing.map((r) => `«${subjects.find((s) => s.id === r.targetId)?.name ?? r.title}»`).join(", ");
        const answer = await choose({
          title: t("rso.replaceManyTitle"), description: t("rso.replaceManyHint", { names }),
          confirmLabel: t("rso.replaceMany"), secondaryLabel: t("rso.skipThese"),
        });
        if (answer === "cancel") return setBusy(false);
        if (answer === "secondary") {
          current = current.map((r) => (replacing.includes(r) ? { ...r, include: false } : r));
          setRows(current);
        }
      }
      const picks = choicesOf(current);
      if (picks.length === 0) {
        toast.error(t("rso.nothingLeft"));
        return setBusy(false);
      }
      let orphans: OrphanAction | null = null;
      const affected = await api.rsoBundleChanges(text, picks);
      if (affected.length > 0) {
        orphans = orphanDecision(await choose({ ...describeAffected(affected), destructive: true }));
        if (!orphans) return setBusy(false);
      }
      const created = await api.applyRsoBundle(text, picks, orphans);
      gradingChanged.emit();
      toast.success(t("rso.appliedMany", { count: formatCount(picks.length, "subjectsCount") }), {
        description: created > 0 ? t("grading.worksCreated", { count: formatCount(created, "worksAcc") }) : undefined,
      });
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
      setBusy(false);
    }
  }

  return (
    <>
      <div className="grid min-w-0 gap-2">
        <p className="font-medium">{t("rso.bundleTitle", { count: formatCount(entries.length, "subjectsCount") })}</p>
        <p className="text-sm text-muted-foreground">{t("rso.bundleHint")}</p>
        <div className="flex justify-end gap-1">
          <Button variant="ghost" size="sm" onClick={() => setRows(setAll(rows, true))}>{t("rso.selectAll")}</Button>
          <Button variant="ghost" size="sm" onClick={() => setRows(setAll(rows, false))}>{t("rso.selectNone")}</Button>
        </div>
        <ul className="divide-y rounded-lg border">
          {rows.map((r) => {
            const entry = entries[r.index];
            const pack = entry.package;
            const conflict = r.targetId !== null ? conflictOf(stats[r.targetId]) : null;
            const taken = takenBy(rows, r.index);
            const id = `rso-row-${r.index}`;
            return (
              <li key={r.index} className={`grid min-w-0 gap-2 p-3 text-sm ${r.valid ? "" : "opacity-70"}`}>
                <div className="flex min-w-0 items-start gap-3">
                  <Checkbox
                    id={id} className="mt-0.5" checked={r.include} disabled={!r.valid || r.targetId === null}
                    onCheckedChange={(v) => setRows(toggle(rows, r.index, v === true))}
                  />
                  <label htmlFor={id} className="min-w-0 flex-1">
                    <span className="block break-words font-medium">{r.title}</span>
                    {pack && (
                      <span className="text-muted-foreground">
                        {t("rso.bundleItem", {
                          control: t(pack.controlType === "credit" ? "grading.control.credit" : "grading.control.exam"),
                          count: formatCount(pack.parts[0]?.items.length ?? 0, "elements"),
                        })}
                      </span>
                    )}
                  </label>
                </div>
                {r.valid ? (
                  <div className="grid min-w-0 gap-1 pl-7">
                    <Select
                      value={r.targetId?.toString() ?? SKIP}
                      onValueChange={(v) => setRows(retarget(rows, r.index, v === SKIP ? null : Number(v)))}
                    >
                      <SelectTrigger className="w-full min-w-0" aria-label={t("rso.target")}><SelectValue /></SelectTrigger>
                      <SelectContent>
                        <SelectItem value={SKIP}>{t("rso.skip")}</SelectItem>
                        {targets.map((s) => (
                          <SelectItem key={s.id} value={s.id.toString()} disabled={taken.includes(s.id)}>{s.name}</SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                    {r.targetId === null && <p className="text-xs text-muted-foreground">{t("rso.notFound")}</p>}
                    {conflict === "rso" && <p className="text-xs text-warning">{t("rso.hasRso")}</p>}
                    {conflict === "works" && <p className="text-xs text-warning">{t("rso.hasWorks")}</p>}
                  </div>
                ) : (
                  <ul className="list-disc space-y-0.5 pl-11 text-xs text-destructive">
                    <li>{t("rso.brokenEntry")}</li>
                    {entry.errors.map((m) => <li key={m}>{m}</li>)}
                  </ul>
                )}
              </li>
            );
          })}
        </ul>
      </div>
      <DialogFooter>
        <Button variant="outline" onClick={onClose}>{t("common.cancel")}</Button>
        <Button onClick={apply} disabled={busy || chosen.length === 0}>
          {t("rso.applyCount", { count: chosen.length })}
        </Button>
      </DialogFooter>
    </>
  );
}
