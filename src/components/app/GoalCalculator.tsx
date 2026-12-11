import { useMemo, useState } from "react";
import GradePill from "@/components/app/GradePill";
import InfoTip from "@/components/app/InfoTip";
import { goalScale } from "@/lib/grading";
import { formatCount, formatNumber, t } from "@/i18n/uk";
import type { GradingSummary } from "@/lib/types";
import { cn } from "@/lib/utils";

const CREDIT = "__credit__";

/** Pick a grade and see how many points are still needed (numbers come from the Rust summary). */
export default function GoalCalculator({ summary }: { summary: GradingSummary }) {
  const targets = summary.forecast.targets;
  const credit = summary.forecast.credit; // credit only: «Залік» = 60 points
  const best = useMemo(
    () => (credit && !credit.achieved ? CREDIT : (targets.find((x) => !x.achieved && x.reachable) ?? targets[0])?.grade ?? ""),
    [targets, credit],
  );
  const [picked, setPicked] = useState<string | null>(null);
  const choice = picked ?? best;
  const target = targets.find((x) => x.grade === choice) ?? targets[0];
  const goalIsCredit = !!credit && choice === CREDIT;
  if (!target && !goalIsCredit) return null;

  // what can still be added, a bonus on top included: the share the goal takes of it
  const remaining = Math.max(0, summary.forecast.maxPossible - summary.earned);
  const percent = (needed: number) => (remaining > 0 ? Math.round((needed / remaining) * 100) : 100);
  let text: string;
  let note: string | null = null;
  if (goalIsCredit && credit) {
    text = credit.achieved
      ? t("grading.credit.goalAchieved")
      : !credit.reachable
        ? t("grading.credit.goalUnreachable", { max: formatCount(summary.forecast.maxPossible, "points") })
        : t("grading.credit.goalNeeded", { needed: formatCount(credit.needed, "points"), possible: formatNumber(remaining) });
    if (!credit.achieved && credit.reachable) note = t("grading.goalPercent", { percent: percent(credit.needed) });
  } else if (target.achieved) {
    text = t("grading.goalAchieved", { grade: target.grade });
  } else if (!target.reachable) {
    text = t("grading.goalUnreachable", { grade: target.grade, max: formatCount(summary.forecast.maxPossible, "points") });
  } else {
    text = t("grading.goalNeeded", { needed: formatCount(target.needed, "points"), possible: formatNumber(remaining) });
    note = t("grading.goalPercent", { percent: percent(target.needed) });
  }

  const scale = goalScale(summary.earned, summary.forecast.maxPossible, goalIsCredit && credit ? credit.min : target.min);
  const bad = !scale.reachable && !scale.achieved;

  return (
    <div className="rounded-xl border bg-card p-4">
      <div className="mb-3 text-[13px] font-medium text-muted-foreground">{t("grading.goal")}</div>
      <div className="mb-3 flex flex-wrap gap-1.5" role="radiogroup" aria-label={t("grading.goalPick")}>
        {credit && (
          <button
            type="button" role="radio" aria-checked={goalIsCredit} onClick={() => setPicked(CREDIT)}
            className={cn(
              "h-7 rounded-md bg-primary/10 px-2.5 text-sm font-semibold text-brand outline-none ring-offset-2 ring-offset-background focus-visible:ring-2 focus-visible:ring-ring",
              goalIsCredit && "ring-2 ring-primary",
              !credit.reachable && !credit.achieved && "bg-muted text-muted-foreground line-through",
            )}
          >
            {t("grading.credit.goalName")}
          </button>
        )}
        {targets.map((x) => (
          <button
            key={x.grade}
            type="button"
            role="radio"
            aria-checked={!goalIsCredit && x.grade === target?.grade}
            onClick={() => setPicked(x.grade)}
            className={cn(
              "rounded-md outline-none ring-offset-2 ring-offset-background focus-visible:ring-2 focus-visible:ring-ring",
              !goalIsCredit && x.grade === target?.grade && "ring-2 ring-primary",
              !x.reachable && !x.achieved && "line-through",
            )}
          >
            <GradePill grade={x.grade} className={!x.reachable && !x.achieved ? "bg-muted text-muted-foreground line-through" : undefined} />
          </button>
        ))}
      </div>
      <div className="mb-3" role="img" aria-label={t("grading.scale.label")}>
        {/* the goal's number sits above its mark and stays inside the card near 0 and 100 */}
        <div className="relative mb-1 h-4">
          <span
            className={cn("absolute bottom-0 -translate-x-1/2 text-xs font-semibold tabular-nums", bad ? "text-destructive" : "text-foreground")}
            style={{ left: `clamp(0.9rem, ${scale.goalPct}%, calc(100% - 0.9rem))` }}
          >
            {formatNumber(scale.goal)}
          </span>
        </div>
        <div className="relative">
          {/* the track is 0-100: muted = out of reach, light = still to earn, solid = earned */}
          <div className="relative h-3 overflow-hidden rounded-full bg-muted-foreground/15">
            <div className="absolute inset-y-0 left-0 bg-primary/35" style={{ width: `${scale.maxPct}%` }} />
            <div className="absolute inset-y-0 left-0 bg-primary" style={{ width: `${scale.earnedPct}%` }} />
          </div>
          <div
            className={cn("absolute -top-1 h-5 w-0.5 -translate-x-1/2 rounded-full ring-2 ring-card", bad ? "bg-destructive" : "bg-foreground")}
            style={{ left: `${scale.goalPct}%` }}
          />
        </div>
        <div className="mt-1 flex justify-between text-xs tabular-nums text-muted-foreground">
          <span>0</span>
          <span>100</span>
        </div>
        {summary.forecast.bonusLeft > 1e-9 && (
          <div className="mt-0.5 text-xs text-muted-foreground">{t("grading.bonusLeft", { count: formatNumber(summary.forecast.bonusLeft) })}</div>
        )}
      </div>
      <p className="flex items-center gap-1.5 text-sm">
        {text}
        {note && <InfoTip>{note}</InfoTip>}
      </p>
      {summary.year?.current === 1 && (
        <p className="mt-1 text-xs text-muted-foreground">
          {t("grading.yearly.secondLeft", { count: formatCount(summary.year.parts.find((p) => p.half === 2)?.remainingMax ?? 0, "points") })}
        </p>
      )}
    </div>
  );
}
