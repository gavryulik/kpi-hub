import { TriangleAlert } from "lucide-react";
import { Link } from "react-router-dom";
import { formatCount, formatNumber, t } from "@/i18n/uk";
import { subjectFill } from "@/lib/color";
import { useSubjects } from "@/lib/subjects";
import type { GroupSummary } from "@/lib/types";
import { cn } from "@/lib/utils";

/** Progress of every part of a combined grading, bonuses, and what was cut or is still missing. */
export default function CombinedCard({ group, total }: { group: GroupSummary; total: number }) {
  const { byId } = useSubjects();
  const entered = group.parts.reduce((s, p) => s + p.earned, 0) + group.bonusEarned;
  return (
    <div className="grid gap-3 rounded-xl border bg-card p-4">
      <div className="text-[13px] font-medium text-muted-foreground">{t("combined.byParts")}</div>
      {group.parts.map((p, i) => {
        const s = byId(p.subjectId);
        const here = i === group.position;
        return (
          <div key={p.subjectId} className="grid gap-1.5">
            <div className="flex items-baseline justify-between gap-3 text-sm">
              <span className="min-w-0 truncate">
                <span className="text-muted-foreground">{t("combined.part", { n: i + 1 })} · </span>
                {here ? (
                  <span className="font-medium">{s?.name}</span>
                ) : (
                  <Link to={`/subjects/${p.subjectId}?tab=grading`} className="font-medium text-brand hover:underline">{s?.name}</Link>
                )}
              </span>
              <span className="shrink-0 tabular-nums">{formatNumber(p.earned)} / {formatNumber(p.maxPoints)}</span>
            </div>
            <div className="h-1.5 overflow-hidden rounded-full bg-muted">
              <div
                className="h-full rounded-full transition-[width] duration-300"
                style={{ width: `${Math.min(100, (p.earned / p.maxPoints) * 100)}%`, background: s ? subjectFill(s.color) : "var(--primary)" }}
              />
            </div>
            {p.raw > p.earned + 1e-9 && <Note>{t("combined.partCut", { raw: formatNumber(p.raw), max: formatNumber(p.maxPoints) })}</Note>}
            {Math.abs(p.described - p.maxPoints) > 1e-9 && (
              <Note>
                {t(p.described < p.maxPoints ? "combined.partMissing" : "combined.partOver", {
                  described: formatCount(p.described, "points"), max: formatCount(p.maxPoints, "pointsGen"),
                })}
              </Note>
            )}
          </div>
        );
      })}
      <div className="flex items-baseline justify-between gap-3 border-t pt-3 text-sm">
        <span className="text-muted-foreground">{t("combined.bonuses", { cap: formatNumber(group.bonusCap) })}</span>
        <span className="tabular-nums">{formatNumber(group.bonusEarned)}</span>
      </div>
      {group.bonusRaw > group.bonusEarned + 1e-9 && (
        <Note>{t("combined.bonusCut", { raw: formatNumber(group.bonusRaw), max: formatNumber(group.bonusCap) })}</Note>
      )}
      {entered > total + 1e-9 && <Note>{t("combined.totalCut", { raw: formatNumber(entered) })}</Note>}
    </div>
  );
}

function Note({ children, className }: { children: React.ReactNode; className?: string }) {
  return (
    <p className={cn("flex items-start gap-1.5 text-xs text-warning", className)}>
      <TriangleAlert className="mt-px size-3.5 shrink-0" /> <span>{children}</span>
    </p>
  );
}
