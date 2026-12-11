import { CircleHelp } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { t } from "@/i18n/uk";
import type { TourPage } from "@/lib/tour";
import { startPageTour } from "@/lib/tourRunner";

export default function PageHeader({
  title, subtitle, leading, actions, tour,
}: { title: string; subtitle?: ReactNode; leading?: ReactNode; actions?: ReactNode; tour?: TourPage }) {
  return (
    <header className="mb-7 flex items-start justify-between gap-4">
      <div className="flex min-w-0 items-center gap-3">
        {leading}
        <div className="min-w-0">
          <div className="flex items-center gap-1">
            <h1 className="truncate text-[22px] font-semibold tracking-tight">{title}</h1>
            {tour && (
              <Tooltip>
                <TooltipTrigger asChild>
                  <Button
                    variant="ghost" size="icon-xs" className="shrink-0 text-muted-foreground hover:text-foreground"
                    aria-label={t("tour.pageHelp")} onClick={() => void startPageTour(tour)}
                  >
                    <CircleHelp />
                  </Button>
                </TooltipTrigger>
                <TooltipContent side="bottom">{t("tour.pageHelp")}</TooltipContent>
              </Tooltip>
            )}
          </div>
          {subtitle && <div className="mt-0.5 text-sm text-muted-foreground">{subtitle}</div>}
        </div>
      </div>
      {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
    </header>
  );
}
