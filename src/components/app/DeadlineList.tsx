import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { toast } from "sonner";
import { Checkbox } from "@/components/ui/checkbox";
import { t } from "@/i18n/uk";
import { errorMessage } from "@/lib/api";
import { deadlineParts, toggleDeadline } from "@/lib/deadlines";
import { canToggleDeadline } from "@/lib/status";
import { useSubjects } from "@/lib/subjects";
import type { DeadlineItem } from "@/lib/types";
import { cn } from "@/lib/utils";
import DueChip from "./DueChip";
import SubjectTag from "./SubjectTag";

const key = (d: DeadlineItem) => `${d.source}-${d.id}`;

/**
 * Deadline rows in one bordered container. Checking a row strikes it through first
 * and only then refreshes, so the user sees what happened before it leaves the list.
 */
export default function DeadlineList({
  items, now, onChanged,
}: {
  items: DeadlineItem[];
  now: number;
  onChanged: () => void;
}) {
  const { byId } = useSubjects();
  const [flipped, setFlipped] = useState<Set<string>>(new Set());

  async function toggle(d: DeadlineItem) {
    const k = key(d);
    setFlipped((s) => new Set(s).add(k));
    try {
      await toggleDeadline(d);
      setTimeout(() => {
        onChanged();
        setFlipped((s) => { const n = new Set(s); n.delete(k); return n; });
      }, 450);
    } catch (e) {
      setFlipped((s) => { const n = new Set(s); n.delete(k); return n; });
      toast.error(errorMessage(e));
    }
  }

  return (
    <ul className="overflow-hidden rounded-xl border bg-card">
      <AnimatePresence initial={false}>
        {items.map((d) => {
          const done = flipped.has(key(d)) ? !d.done : d.done;
          const { head, topic } = deadlineParts(d);
          return (
            <motion.li
              key={key(d)}
              layout
              initial={{ opacity: 0, height: 0 }}
              animate={{ opacity: 1, height: "auto" }}
              exit={{ opacity: 0, height: 0 }}
              transition={{ duration: 0.18, ease: "easeOut" }}
              className="border-b last:border-b-0"
            >
              <div className="flex h-12 items-center gap-3 px-3.5">
                <span className="flex" title={canToggleDeadline(d) ? undefined : t("deadlines.noReopen")}>
                  <Checkbox
                    checked={done} disabled={!canToggleDeadline(d)}
                    onCheckedChange={() => toggle(d)} aria-label={head}
                  />
                </span>
                <div className={"flex min-w-0 flex-1 items-baseline gap-2"}>
                  <span className={cn("max-w-full shrink-0 truncate text-[13.5px] font-medium", done && "text-muted-foreground line-through")}>{head}</span>
                  {topic && <span className="truncate text-[13px] text-muted-foreground">{topic}</span>}
                </div>
                <SubjectTag subject={byId(d.subjectId)} />
                <DueChip dueAt={d.dueAt} now={now} done={done} />
                <span className="w-7" />
              </div>
            </motion.li>
          );
        })}
      </AnimatePresence>
    </ul>
  );
}

