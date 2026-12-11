import { useState } from "react";
import { toast } from "sonner";
import FormDialog from "@/components/app/FormDialog";
import { Input } from "@/components/ui/input";
import { formatNumber, t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { joinParts, assignmentParts } from "@/lib/deadlines";
import { topicOf } from "@/lib/topic";
import { gradingChanged } from "@/lib/events";
import type { Assignment } from "@/lib/types";
import { pointsError } from "@/lib/workForm";

/** Asked when a work with an РСО element is handed in. «Пропустити» leaves the grade for later. */
export default function ScorePrompt({
  work, itemName, max, onClose,
}: { work: Assignment; itemName: string; max: number; onClose: () => void }) {
  const [points, setPoints] = useState(work.points?.toString() ?? "");
  const [busy, setBusy] = useState(false);
  const problem = pointsError(points, max);
  // the element is named only when it says more than the work's own label
  const element = topicOf(work.kind, work.number, itemName);

  async function save() {
    setBusy(true);
    try {
      await api.setAssignmentPoints(work.id, Number(points));
      gradingChanged.emit();
      toast.success(t("common.saved"));
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
      setBusy(false);
    }
  }

  return (
    <FormDialog
      title={t("grading.askPointsTitle")}
      description={<span className="break-words">{joinParts(assignmentParts(work))}{element && element !== assignmentParts(work).topic && ` · ${element}`}</span>}
      onClose={onClose} onSubmit={save} busy={busy} canSubmit={points.trim() !== "" && !problem}
      cancelLabel={t("grading.askPointsSkip")}
    >
      <div className="flex items-center gap-3">
        <Input
          autoFocus type="number" min={0} step={0.5} className="w-28" aria-label={t("assignments.points")} aria-invalid={!!problem}
          value={points} onChange={(e) => setPoints(e.target.value)}
        />
        <span className="text-sm text-muted-foreground">{t("grading.askPointsOutOf", { max: formatNumber(max) })}</span>
      </div>
      {problem && (
        <p role="alert" className="text-xs text-destructive">
          {problem === "over" ? t("grading.pointsOver", { max: formatNumber(max) }) : t("grading.pointsNegative")}
        </p>
      )}
    </FormDialog>
  );
}
