import { onColor } from "@/lib/color";
import { subjectInitials } from "@/lib/subjects";
import type { Subject } from "@/lib/types";
import { cn } from "@/lib/utils";

/** Colored square with the subject's initials — the subject's visual identity. */
export default function SubjectTile({ subject, className }: { subject: Pick<Subject, "name" | "shortName" | "color">; className?: string }) {
  return (
    <div
      className={cn("grid size-9 shrink-0 place-items-center rounded-lg text-[11px] font-semibold tracking-tight", className)}
      style={{ background: subject.color, color: onColor(subject.color) }}
    >
      {subjectInitials(subject)}
    </div>
  );
}
