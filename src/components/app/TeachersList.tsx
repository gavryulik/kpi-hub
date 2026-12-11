import { t } from "@/i18n/uk";
import type { Subject, TeacherRole } from "@/lib/types";

/** Teachers of a subject with what each of them teaches: «Кленовий М. І. — практика, лабораторні». */
export default function TeachersList({ subject }: { subject: Pick<Subject, "teachers" | "teacherRoles"> }) {
  if (subject.teachers.length === 0) return null;
  return (
    <section className="mb-6" aria-label={t("subjects.teachersTitle")}>
      <h2 className="mb-2 text-[13px] font-medium text-muted-foreground">{t("subjects.teachersTitle")}</h2>
      <ul className="flex flex-wrap gap-2">
        {subject.teachers.map((name) => {
          const roles: TeacherRole[] = subject.teacherRoles[name] ?? [];
          return (
            <li key={name} className="rounded-lg border bg-card px-3 py-1.5 text-[13px]">
              <span className="font-medium">{name}</span>
              {roles.length > 0 && (
                <span className="text-muted-foreground"> - {roles.map((r) => t(`subjects.roles.${r}`)).join(", ")}</span>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
