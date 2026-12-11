import { TriangleAlert } from "lucide-react";
import { StatusPill } from "@/components/app/StatusBadge";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { formatNumber, t } from "@/i18n/uk";
import { assignmentParts } from "@/lib/deadlines";
import { useReadOnly } from "@/lib/readOnly";
import type { Assignment, GradingItemSummary } from "@/lib/types";

/** «Без елемента РСО»: works that count for nothing until they are linked to an item. */
export default function DetachedWorks({
  works, items, onBind,
}: { works: Assignment[]; items: GradingItemSummary[]; onBind: (work: Assignment, itemId: string) => void }) {
  const readOnly = useReadOnly();
  if (works.length === 0) return null;
  return (
    <section>
      <h2 className="mb-2.5 text-[13px] font-medium text-muted-foreground">{t("grading.detached.title")}</h2>
      <div className="overflow-hidden rounded-xl border border-warning/40 bg-card">
        <p className="flex items-start gap-2 border-b border-warning/30 bg-warning/12 px-4 py-2.5 text-sm text-warning">
          <TriangleAlert className="mt-0.5 size-4 shrink-0" />
          {t("grading.detached.warning")}
        </p>
        <ul className="divide-y">
          {works.map((w) => (
            <li key={w.id} className="flex items-center gap-3 px-4 py-2.5">
              <span className="min-w-0 flex-1 truncate text-[13.5px]">
                <span className="font-medium">{assignmentParts(w).head}</span>
                {assignmentParts(w).topic && <span className="ml-2 text-muted-foreground">{assignmentParts(w).topic}</span>}
              </span>
              <StatusPill status={w.status} className="hidden sm:inline-flex" />
              <span className="w-16 text-right text-sm tabular-nums text-muted-foreground line-through decoration-warning/60">
                {w.points !== null ? formatNumber(w.points) : "-"}
              </span>
              {!readOnly && <Select value="" onValueChange={(id) => onBind(w, id)}>
                <SelectTrigger className="w-52" aria-label={t("grading.detached.bind")}>
                  <SelectValue placeholder={t("grading.detached.bind")} />
                </SelectTrigger>
                <SelectContent>
                  {items.map((it) => <SelectItem key={it.id} value={it.id}>{it.name}</SelectItem>)}
                </SelectContent>
              </Select>}
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
