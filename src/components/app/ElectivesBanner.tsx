import { ListChecks } from "lucide-react";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n/uk";
import { electivesRequested } from "@/lib/events";
import { useElectives } from "@/lib/useElectives";

/** Quiet reminder that some overlapping disciplines are not decided yet. */
export default function ElectivesBanner() {
  const electives = useElectives();
  if (!electives || electives.pending.length === 0) return null;
  return (
    <div className="mb-6 flex flex-wrap items-center gap-3 rounded-xl border border-dashed px-4 py-3">
      <ListChecks className="size-4 text-muted-foreground" />
      <span className="mr-auto min-w-0">
        <span className="block text-sm font-medium">{t("electives.bannerNew")}</span>
        <span className="block text-xs text-muted-foreground">{t("electives.bannerText")}</span>
      </span>
      <Button size="sm" variant="outline" onClick={() => electivesRequested.emit("pending")}>{t("electives.bannerAction")}</Button>
    </div>
  );
}
