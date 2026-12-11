import { t } from "@/i18n/uk";
import type { LessonKind } from "@/lib/types";
import { cn } from "@/lib/utils";

export const KIND_STYLE: Record<LessonKind, string> = {
  lec: "bg-info/12 text-info",
  prac: "bg-success/12 text-success",
  lab: "bg-violet/12 text-violet",
  other: "bg-muted text-muted-foreground",
};

export default function KindPill({ kind, className }: { kind: LessonKind; className?: string }) {
  return (
    <span
      title={t(`schedule.kinds.${kind}`)}
      className={cn("inline-flex h-5 w-11 shrink-0 items-center justify-center rounded-md text-[11px] font-medium", KIND_STYLE[kind], className)}
    >
      {t(`schedule.kindsShort.${kind}`)}
    </span>
  );
}
