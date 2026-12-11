import { subjectFill } from "@/lib/color";
import { Link } from "react-router-dom";
import { t } from "@/i18n/uk";
import type { Subject } from "@/lib/types";

export default function SubjectTag({ subject }: { subject?: Subject }) {
  if (!subject) return <span className="text-xs text-muted-foreground">{t("deadlines.noSubject")}</span>;
  return (
    <Link
      to={`/subjects/${subject.id}`}
      className="inline-flex max-w-36 items-center gap-1.5 rounded-md px-1.5 py-0.5 text-xs text-muted-foreground hover:bg-accent hover:text-foreground"
    >
      <span className="size-2 shrink-0 rounded-[2px]" style={{ background: subjectFill(subject.color) }} />
      <span className="truncate">{subject.shortName || subject.name}</span>
    </Link>
  );
}
