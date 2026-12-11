import { Circle, CircleCheck, CircleDashed, Send, type LucideIcon } from "lucide-react";
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem,
  DropdownMenuSeparator, DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { t } from "@/i18n/uk";
import { canMoveTo } from "@/lib/status";
import { STATUSES, type Status } from "@/lib/types";
import { cn } from "@/lib/utils";

export const STATUS_STYLE: Record<Status, { icon: LucideIcon; cls: string }> = {
  todo: { icon: Circle, cls: "bg-muted text-muted-foreground" },
  in_progress: { icon: CircleDashed, cls: "bg-info/12 text-info" },
  done: { icon: CircleCheck, cls: "bg-success/12 text-success" },
  submitted: { icon: Send, cls: "bg-violet/12 text-violet" },
};

export function StatusPill({ status, className }: { status: Status; className?: string }) {
  const { icon: Icon, cls } = STATUS_STYLE[status];
  return (
    <span className={cn("inline-flex h-6 items-center gap-1.5 rounded-md px-2 text-xs font-medium whitespace-nowrap", cls, className)}>
      <Icon className="size-3.5" strokeWidth={2} />
      {t(`assignments.statuses.${status}`)}
    </span>
  );
}

/** Status pill that opens a menu to move the work forward. «Здано» is final: just the pill. */
export default function StatusBadge({ status, onChange }: { status: Status; onChange: (s: Status) => void }) {
  if (status === "submitted") {
    return (
      <span className="flex" title={t("assignments.statusFinal")}>
        <StatusPill status={status} />
      </span>
    );
  }
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        aria-label={t("assignments.changeStatus")}
        className="rounded-md outline-none transition-opacity hover:opacity-80 focus-visible:ring-2 focus-visible:ring-ring"
      >
        <StatusPill status={status} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-48">
        <DropdownMenuLabel className="text-xs text-muted-foreground">{t("assignments.changeStatus")}</DropdownMenuLabel>
        <DropdownMenuSeparator />
        <DropdownMenuRadioGroup value={status} onValueChange={(v) => v !== status && onChange(v as Status)}>
          {STATUSES.map((s) => {
            const { icon: Icon, cls } = STATUS_STYLE[s];
            return (
              <DropdownMenuRadioItem key={s} value={s} disabled={!canMoveTo(status, s)}>
                <Icon className={cn("size-4 bg-transparent!", cls)} />
                {t(`assignments.statuses.${s}`)}
              </DropdownMenuRadioItem>
            );
          })}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
