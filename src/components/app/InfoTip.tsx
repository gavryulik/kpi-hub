import { Info } from "lucide-react";
import { t } from "@/i18n/uk";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";

/** A small «i» that holds the long explanation, so the card itself stays short. Opens on hover and focus. */
export default function InfoTip({ children }: { children: React.ReactNode }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          type="button" aria-label={t("grading.info")}
          className="inline-flex size-5 shrink-0 items-center justify-center rounded-full text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
        >
          <Info className="size-3.5" />
        </button>
      </TooltipTrigger>
      <TooltipContent side="top" className="max-w-72 text-pretty text-left leading-relaxed"><div>{children}</div></TooltipContent>
    </Tooltip>
  );
}
