import { GraduationCap } from "lucide-react";
import ExamRow from "@/components/app/ExamRow";
import { t } from "@/i18n/uk";
import { useExams } from "@/lib/useExams";

/** The subject's exams / credits from the session schedule. Hidden when there are none. */
export default function SubjectExams({ subjectId }: { subjectId: number }) {
  const view = useExams();
  const mine = (view?.exams ?? []).filter((e) => e.subjectId === subjectId && (e.upcoming || e.changed));
  if (mine.length === 0) return null;
  return (
    <section className="mb-5">
      <h2 className="mb-2 flex items-center gap-1.5 text-[13px] font-medium text-muted-foreground">
        <GraduationCap className="size-4" /> {t("session.subjectTitle")}
      </h2>
      <div className="divide-y overflow-hidden rounded-xl border bg-card">
        {mine.map((e) => <ExamRow key={e.id} exam={e} highlight={e.id === view?.nextId} withDate />)}
      </div>
    </section>
  );
}
