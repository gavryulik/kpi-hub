import { Archive, BookOpen, ChevronDown, Plus } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import EmptyState from "@/components/app/EmptyState";
import PageHeader from "@/components/app/PageHeader";
import AdmissionChip from "@/components/app/AdmissionChip";
import GradePill from "@/components/app/GradePill";
import SubjectTile from "@/components/app/SubjectTile";
import { Button } from "@/components/ui/button";
import { formatCount, t } from "@/i18n/uk";
import { groupArchive } from "@/lib/archive";
import { useSubjects } from "@/lib/subjects";
import { cn } from "@/lib/utils";
import SubjectForm from "./SubjectForm";

export default function SubjectsList() {
  const { subjects, archived, terms, openCounts, stats, reload } = useSubjects();
  const navigate = useNavigate();
  const [creating, setCreating] = useState(false);
  const [archiveOpen, setArchiveOpen] = useState(false);
  const archive = groupArchive(archived, terms);
  const addButton = (
    <Button onClick={() => setCreating(true)}>
      <Plus /> {t("subjects.add")}
    </Button>
  );

  return (
    <div>
      <PageHeader title={t("nav.subjects")} actions={subjects.length > 0 ? addButton : undefined} />
      {subjects.length === 0 ? (
        <EmptyState
          icon={BookOpen} title={t("subjects.emptyTitle")}
          text={archived.length > 0 ? t("subjects.allArchived") : t("subjects.emptyText")} action={addButton}
        />
      ) : (
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {subjects.map((s) => (
            <Link
              key={s.id}
              to={`/subjects/${s.id}`}
              className="group flex flex-col gap-3 rounded-xl border bg-card p-4 outline-none transition-colors hover:border-foreground/20 focus-visible:ring-2 focus-visible:ring-ring"
            >
              <div className="flex items-center gap-3">
                <SubjectTile subject={s} />
                <div className="min-w-0">
                  <div className="truncate font-medium">{s.name}</div>
                  {s.teachers.length > 0 && <div className="truncate text-xs text-muted-foreground">{s.teachers.join(", ")}</div>}
                </div>
              </div>
              <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5 text-xs text-muted-foreground">
                <span>{formatCount(openCounts[s.id] ?? 0, "openAssignments")}</span>
                {stats[s.id] && stats[s.id].works.total > 0 && (
                  <span className="tabular-nums" title={t("rating.worksDone")}>
                    {stats[s.id].works.done} / {stats[s.id].works.total}
                  </span>
                )}
              </div>
              {stats[s.id]?.rso && (
                <div className="flex flex-wrap items-center gap-2">
                  {stats[s.id].rso!.grade && stats[s.id].rso!.verdict !== "credited" && <GradePill grade={stats[s.id].rso!.grade!} className="h-6 min-w-8 text-xs" />}
                  <AdmissionChip rso={stats[s.id].rso!} />
                  {stats[s.id].group && (
                    <span className="inline-flex h-6 items-center rounded-md bg-muted px-2 text-xs text-muted-foreground" title={stats[s.id].group!.name}>
                      {t("combined.shared")}
                    </span>
                  )}
                </div>
              )}
            </Link>
          ))}
        </div>
      )}
      {archive.length > 0 && (
        <section className="mt-8">
          <button
            type="button" aria-expanded={archiveOpen} onClick={() => setArchiveOpen((o) => !o)}
            className="flex items-center gap-2 text-[13px] font-medium text-muted-foreground outline-none hover:text-foreground focus-visible:underline"
          >
            <Archive className="size-4" />
            {t("archive.title")}
            <span className="tabular-nums">{archived.length}</span>
            <ChevronDown className={cn("size-4 transition-transform", archiveOpen && "rotate-180")} />
          </button>
          {archiveOpen && (
            <div className="mt-3 space-y-4">
              <p className="text-sm text-muted-foreground">{t("archive.hint")}</p>
              {archive.map((g) => (
                <div key={g.term?.id ?? "none"}>
                  <h3 className="mb-2 text-[13px] font-medium text-muted-foreground">{g.term?.label ?? t("archive.noTerm")}</h3>
                  <ul className="divide-y overflow-hidden rounded-xl border bg-card">
                    {g.subjects.map((s) => (
                      <li key={s.id}>
                        <Link to={`/subjects/${s.id}`} className="flex items-center gap-3 px-3.5 py-2.5 outline-none hover:bg-muted/50 focus-visible:bg-muted/50">
                          <SubjectTile subject={s} className="size-7 rounded-md text-[11px]" />
                          <span className="min-w-0 flex-1 truncate text-sm">{s.name}</span>
                          {stats[s.id]?.rso?.grade && <GradePill grade={stats[s.id].rso!.grade!} className="h-6 min-w-8 text-xs" />}
                          {stats[s.id]?.rso && (
                            <span className="text-xs tabular-nums text-muted-foreground">{formatCount(stats[s.id].rso!.earned, "points")}</span>
                          )}
                        </Link>
                      </li>
                    ))}
                  </ul>
                </div>
              ))}
            </div>
          )}
        </section>
      )}
      {creating && (
        <SubjectForm
          onClose={() => setCreating(false)}
          onSaved={(s) => { setCreating(false); reload(); navigate(`/subjects/${s.id}`); }}
        />
      )}
    </div>
  );
}
