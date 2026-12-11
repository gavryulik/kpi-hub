import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { formatCount, t } from "@/i18n/uk";
import { electiveAnswer, slotsText } from "@/lib/electives";
import type { Elective } from "@/lib/types";

/**
 * «Позначте свої»: one checkbox per discipline, with the slots where it overlaps. «Пропустити» hides
 * nothing; closing the window decides nothing.
 */
export default function ElectivesDialog({
  list, busy, onSave, onSkip, onClose,
}: {
  list: Elective[];
  busy: boolean;
  onSave: (shown: string[], hidden: string[]) => void;
  onSkip: () => void;
  onClose: () => void;
}) {
  const [marked, setMarked] = useState(() => new Set(list.filter((e) => e.checked).map((e) => e.name)));
  const toggle = (name: string, on: boolean) =>
    setMarked((m) => {
      const next = new Set(m);
      if (on) next.add(name);
      else next.delete(name);
      return next;
    });
  const { shown, hidden } = electiveAnswer(list, marked);

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="flex max-h-[85vh] flex-col sm:max-w-lg" aria-describedby={undefined}>
        <DialogHeader>
          <DialogTitle>{t("electives.title")}</DialogTitle>
          <p className="text-sm text-muted-foreground">{t("electives.intro")}</p>
        </DialogHeader>
        <ul className="min-h-0 flex-1 divide-y overflow-y-auto rounded-lg border">
          {list.map((e) => (
            <li key={e.name}>
              <label className="flex cursor-pointer items-start gap-3 px-3 py-2.5 hover:bg-accent/40">
                <Checkbox className="mt-0.5" checked={marked.has(e.name)} onCheckedChange={(v) => toggle(e.name, v === true)} />
                <span className="min-w-0">
                  <span className="block text-sm font-medium">{e.name}</span>
                  <span className="block text-xs text-muted-foreground">{slotsText(e.slots)}</span>
                </span>
              </label>
            </li>
          ))}
        </ul>
        <p className="text-xs text-muted-foreground">
          {shown.length === 0
            ? t("electives.nothingMarked")
            : hidden.length > 0 && t("electives.willHide", { count: formatCount(hidden.length, "disciplines") })}
        </p>
        <DialogFooter>
          <Button type="button" variant="outline" onClick={onSkip} disabled={busy}>{t("electives.skip")}</Button>
          <Button type="button" onClick={() => onSave(shown, hidden)} disabled={busy || shown.length === 0}>{t("common.save")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
