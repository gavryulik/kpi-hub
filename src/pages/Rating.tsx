import { subjectFill } from "@/lib/color";
import { Trophy } from "lucide-react";
import { Link, useNavigate } from "react-router-dom";
import AdmissionChip from "@/components/app/AdmissionChip";
import EmptyState from "@/components/app/EmptyState";
import GradePill from "@/components/app/GradePill";
import PageHeader from "@/components/app/PageHeader";
import SubjectTile from "@/components/app/SubjectTile";
import { Button } from "@/components/ui/button";
import { formatNumber, t } from "@/i18n/uk";
import { ratingRows } from "@/lib/rating";
import { usePageTour } from "@/lib/usePageTour";
import { useSubjects } from "@/lib/subjects";

/** Summary over all subjects: points, grade, admission, finished works. */
export default function Rating() {
  usePageTour("rating");
  const { subjects, stats } = useSubjects();
  const navigate = useNavigate();

  return (
    <div>
      <PageHeader tour="rating" title={t("nav.rating")} subtitle={t("rating.subtitle")} />
      {subjects.length === 0 ? (
        <EmptyState
          tour="rating-empty"
          icon={Trophy}
          title={t("rating.emptyTitle")}
          text={t("rating.emptyText")}
          action={<Button onClick={() => navigate("/subjects")}>{t("nav.subjects")}</Button>}
        />
      ) : (
        <div data-tour="rating-list" className="overflow-hidden rounded-xl border bg-card">
          <div className="hidden grid-cols-[minmax(0,1fr)_14rem_12rem_5rem] gap-4 border-b px-4 py-2 text-xs text-muted-foreground md:grid">
            <span>{t("rating.subject")}</span>
            <span>{t("rating.points")}</span>
            <span>{t("rating.admission")}</span>
            <span className="text-right">{t("rating.worksDone")}</span>
          </div>
          <ul className="divide-y">
            {ratingRows(subjects, stats).map(({ subject: s, title, parts, rso, works }, i) => {
              const pct = rso ? Math.min(100, rso.earned) : 0;
              return (
                <li key={s.id}>
                  <Link
                    data-tour={i === 0 ? "rating-row" : undefined}
                    to={`/subjects/${s.id}?tab=grading`}
                    className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 gap-y-2 px-4 py-3 outline-none hover:bg-accent/50 focus-visible:bg-accent/50 md:grid-cols-[minmax(0,1fr)_14rem_12rem_5rem]"
                  >
                    <span className="flex min-w-0 items-center gap-3">
                      <SubjectTile subject={s} className="size-8 rounded-md text-[10px]" />
                      <span className="min-w-0">
                        <span className="block truncate text-[13.5px] font-medium">{title}</span>
                        {parts && <span className="block text-xs tabular-nums text-muted-foreground">{parts}</span>}
                        {rso?.yearPart && (
                          <span className="block text-xs tabular-nums text-muted-foreground">
                            {t("grading.yearly.ratingHalf", { n: rso.yearPart.half, earned: formatNumber(rso.yearPart.earned), max: formatNumber(rso.yearPart.max) })}
                          </span>
                        )}
                      </span>
                    </span>
                    {rso ? (
                      <>
                        <span data-tour={i === 0 ? "rating-points" : undefined} className="flex items-center gap-3">
                          <span className="w-12 text-right text-[15px] font-semibold tabular-nums">{formatNumber(rso.earned)}</span>
                          <span className="h-1.5 flex-1 overflow-hidden rounded-full bg-muted">
                            <span className="block h-full rounded-full" style={{ width: `${pct}%`, background: subjectFill(s.color) }} />
                          </span>
                          {rso.grade && rso.verdict !== "credited" && <GradePill grade={rso.grade} className="h-6 min-w-8 text-xs" />}
                        </span>
                        <span data-tour={i === 0 ? "rating-admission" : undefined}><AdmissionChip rso={rso} /></span>
                      </>
                    ) : (
                      <span className="text-[13px] text-muted-foreground md:col-span-2">
                        {t("rating.noRso")} · <span className="text-brand">{t("rating.setup")}</span>
                      </span>
                    )}
                    <span className="hidden text-right text-[13px] tabular-nums text-muted-foreground md:block">
                      {works && works.total > 0 ? `${works.done} / ${works.total}` : "-"}
                    </span>
                  </Link>
                </li>
              );
            })}
          </ul>
        </div>
      )}
    </div>
  );
}
