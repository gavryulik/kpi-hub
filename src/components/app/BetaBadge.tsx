import { Badge } from "@/components/ui/badge";
import { t } from "@/i18n/uk";

/** Small muted-accent marker for features that are still being tuned (e.g. in a dialog title). */
export default function BetaBadge() {
  return (
    <Badge variant="secondary" className="h-5 bg-primary/10 px-1.5 text-[11px] font-medium text-brand">
      {t("syllabus.beta")}
    </Badge>
  );
}

/**
 * The same marker for the inside of a button: it takes the button's text color and a translucent
 * tint of it as background (lighter than the button on the accent one), and the button's own gap
 * puts it at the same distance from the text as the icon.
 */
export function BetaTag() {
  return (
    <span className="rounded-[5px] bg-current/20 px-1.5 text-[10px] leading-4 font-medium">
      {t("syllabus.beta")}
    </span>
  );
}
