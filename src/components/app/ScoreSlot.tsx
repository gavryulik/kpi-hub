import { useState } from "react";
import { MoreHorizontal, Trash2 } from "lucide-react";
import { toast } from "sonner";
import NumberField from "@/components/app/NumberField";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuSeparator, DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { StatusPill } from "@/components/app/StatusBadge";
import { formatNumber, t } from "@/i18n/uk";
import { useReadOnly } from "@/lib/readOnly";
import { cn } from "@/lib/utils";
import type { GradingItemSummary, GradingSlot } from "@/lib/types";
import { isNumbered } from "@/lib/grading";
import { workHead } from "@/lib/deadlines";
import { topicOf } from "@/lib/topic";
import type { Kind } from "@/lib/types";

/** One work of a grading item: its name, status and an inline field for the points. */
export default function ScoreSlot({
  item, slot, emptyNumber, onCommit, onOpen, onCreate, extra,
}: {
  item: GradingItemSummary;
  slot: GradingSlot;
  /** Number a work created from this empty slot would get. */
  emptyNumber: number;
  onCommit: (points: number | null) => void;
  onOpen: () => void;
  /** Opens «Нова робота» for an empty slot. */
  onCreate: () => void;
  /** For works beyond the item's count: where they can go, or delete them. */
  extra?: { targets: { id: string; name: string }[]; onMove: (itemId: string) => void; onDelete: () => void };
}) {
  const exists = slot.assignmentId !== null;
  const numbered = isNumbered(item.kind);
  // a refused value is not left in the field: a new key puts the saved one back
  const [reset, setReset] = useState(0);
  const label = exists
    ? numbered && slot.kind ? workHead(slot.kind as Kind, slot.number) : slot.title || item.name
    : numbered
      ? workHead(item.kind as Kind, emptyNumber)
      : item.count > 1 ? `${item.name} ${emptyNumber}` : item.name;
  const topic = exists && numbered && slot.kind ? topicOf(slot.kind, slot.number, slot.title ?? "") : "";
  const over = slot.points !== null && slot.points > item.maxPoints;
  const readOnly = useReadOnly();

  if (readOnly) {
    return (
      <div className="flex h-11 items-center gap-3 px-4">
        <span className={cn("min-w-0 flex-1 truncate text-[13.5px]", exists ? "font-medium" : "text-muted-foreground")}>
          {label}
          {topic && <span className="ml-2 font-normal text-muted-foreground">{topic}</span>}
          {!exists && <span className="ml-2 text-xs">{t("grading.emptySlot")}</span>}
        </span>
        {slot.status && <StatusPill status={slot.status} className="hidden sm:inline-flex" />}
        <span className="w-20 text-right text-sm tabular-nums">{slot.points !== null ? formatNumber(slot.points) : "-"}</span>
        <span className="w-14 text-xs tabular-nums text-muted-foreground">{t("grading.maxOne", { max: formatNumber(item.maxPoints) })}</span>
      </div>
    );
  }

  return (
    <div className={"flex h-11 items-center gap-3 px-4"}>
      <button
        type="button"
        onClick={exists ? onOpen : onCreate}
        title={slot.extra ? t("grading.extra") : undefined}
        className={cn(
          "min-w-0 flex-1 truncate text-left text-[13.5px] outline-none focus-visible:underline",
          exists ? "font-medium hover:underline" : "text-muted-foreground hover:underline",
          slot.extra && "text-muted-foreground",
        )}
      >
        {label}
        {topic && <span className="ml-2 font-normal text-muted-foreground">{topic}</span>}
        {!exists && <span className="ml-2 text-xs">{t("grading.emptySlot")}</span>}
      </button>
      {!exists && <Button variant="ghost" size="sm" className="shrink-0" onClick={onCreate}>{t("grading.createSlot")}</Button>}
      {slot.status && <StatusPill status={slot.status} className="hidden sm:inline-flex" />}
      <div className="flex items-center gap-2">
        <NumberField
          key={reset}
          className={cn("h-8 w-20 text-right tabular-nums", over && "border-warning")}
          min={0} step={0.5} placeholder={t("grading.noPoints")}
          aria-label={label}
          title={over ? t("grading.overMax", { max: formatNumber(item.maxPoints) }) : undefined}
          value={slot.points}
          onCommit={(v) => {
            if (v !== null && v < 0) {
              // BUG-09: the same words as the work dialog, and the field shows the saved points again
              toast.error(t("grading.pointsNegative"));
              setReset((r) => r + 1);
              return;
            }
            if (v !== slot.points) onCommit(v);
          }}
        />
        <span className="w-14 text-xs tabular-nums text-muted-foreground">
          {t("grading.maxOne", { max: formatNumber(item.maxPoints) })}
        </span>
        {slot.extra && extra && (
          <DropdownMenu modal={false}>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="icon-sm" aria-label={t("common.actions")}><MoreHorizontal /></Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-56">
              {extra.targets.length > 0 && (
                <>
                  <DropdownMenuLabel className="text-xs text-muted-foreground">{t("grading.extraMove")}</DropdownMenuLabel>
                  {extra.targets.map((x) => (
                    <DropdownMenuItem key={x.id} onSelect={() => extra.onMove(x.id)}>{x.name}</DropdownMenuItem>
                  ))}
                  <DropdownMenuSeparator />
                </>
              )}
              <DropdownMenuItem variant="destructive" onSelect={extra.onDelete}>
                <Trash2 /> {t("grading.extraDelete")}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        )}
      </div>
    </div>
  );
}
