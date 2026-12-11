import type { FormEvent, ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogClose, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { t } from "@/i18n/uk";

/** Modal form: title, fields, Скасувати / Зберегти. Enter submits. */
export default function FormDialog({
  title, description, onClose, onSubmit, busy, canSubmit = true, submitLabel, cancelLabel, extraActions, children,
}: {
  description?: ReactNode;
  /** Left-aligned footer actions (e.g. Видалити). */
  extraActions?: ReactNode;
  title: string;
  onClose: () => void;
  onSubmit: () => void;
  busy?: boolean;
  canSubmit?: boolean;
  /** Text of the submit button; «Зберегти» by default. */
  submitLabel?: string;
  cancelLabel?: string;
  children: ReactNode;
}) {
  const submit = (e: FormEvent) => { e.preventDefault(); if (canSubmit && !busy) onSubmit(); };
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-md" aria-describedby={undefined}>
        <form onSubmit={submit} className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-5">
          <DialogHeader>
            <DialogTitle>{title}</DialogTitle>
            {description && <div className="text-sm text-muted-foreground">{description}</div>}
          </DialogHeader>
          <div className="grid grid-cols-[minmax(0,1fr)] gap-4">{children}</div>
          <DialogFooter>
            {extraActions && <div className="mr-auto flex gap-2">{extraActions}</div>}
            <DialogClose asChild>
              <Button type="button" variant="outline">{cancelLabel ?? t("common.cancel")}</Button>
            </DialogClose>
            <Button type="submit" disabled={busy || !canSubmit}>{submitLabel ?? t("common.save")}</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
