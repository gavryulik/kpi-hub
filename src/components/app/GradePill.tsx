import { cn } from "@/lib/utils";

const tone: Record<string, string> = {
  A: "bg-success/12 text-success",
  B: "bg-teal/12 text-teal",
  C: "bg-lime/12 text-lime",
  D: "bg-warning/12 text-warning",
  E: "bg-orange/12 text-orange",
  FX: "bg-destructive/12 text-destructive",
};

/** Grade letter as a pill; unknown (custom scale) grades get a neutral tone. */
export default function GradePill({ grade, className }: { grade: string; className?: string }) {
  return (
    <span
      className={cn(
        "inline-flex h-7 min-w-9 items-center justify-center rounded-md px-2 text-sm font-semibold",
        tone[grade] ?? "bg-primary/10 text-brand",
        className,
      )}
    >
      {grade}
    </span>
  );
}
