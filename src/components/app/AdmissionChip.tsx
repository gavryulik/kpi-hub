import { standingText, verdictTone, type VerdictTone } from "@/lib/grading";
import type { RsoBrief } from "@/lib/types";
import { cn } from "@/lib/utils";

const tone: Record<VerdictTone, string> = {
  good: "bg-success/12 text-success",
  warn: "bg-warning/12 text-warning",
  bad: "bg-destructive/12 text-destructive",
};

/** Standing by the form of control: «Зараховано · B» / «Потрібно ще N», or admission to the exam. */
export default function AdmissionChip({ rso, className }: { rso: RsoBrief; className?: string }) {
  if (rso.verdict === "no_admission") return null;
  return (
    <span
      className={cn(
        "inline-flex h-6 items-center rounded-md px-2 text-xs font-medium whitespace-nowrap",
        tone[verdictTone(rso.verdict)],
        className,
      )}
    >
      {standingText(rso)}
    </span>
  );
}
