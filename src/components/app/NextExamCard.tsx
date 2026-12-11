import { onColor } from "@/lib/color";
import { GraduationCap } from "lucide-react";
import { Link } from "react-router-dom";
import { examLine, nextExam, nextExamTitle } from "@/lib/exams";
import { useSubjects } from "@/lib/subjects";
import { useExams } from "@/lib/useExams";

/** «Екзамен з АСД через 3 дні, 12:20, ауд. …» on «Сьогодні». Shown only when an exam is within a month. */
export default function NextExamCard() {
  const view = useExams();
  const { byId } = useSubjects();
  const e = view && nextExam(view.exams, view.nextId);
  if (!e || e.daysLeft === null || e.daysLeft > 30) return null;
  const subject = byId(e.subjectId);
  return (
    <Link
      to="/schedule?tab=session"
      data-tour="next-exam"
      className="mb-8 flex items-center gap-3 rounded-xl border bg-card px-4 py-3 outline-none hover:bg-accent/40 focus-visible:ring-2 focus-visible:ring-ring"
    >
      <span className="grid size-9 shrink-0 place-items-center rounded-lg" style={subject ? { background: subject.color, color: onColor(subject.color) } : { background: "var(--primary)", color: "var(--primary-foreground)" }}>
        <GraduationCap className="size-5" />
      </span>
      <span className="min-w-0">
        <span className="block text-[11.5px] font-medium text-muted-foreground">{nextExamTitle(e)}</span>
        <span className="block truncate text-sm font-medium">{examLine(e, subject)}</span>
      </span>
    </Link>
  );
}
