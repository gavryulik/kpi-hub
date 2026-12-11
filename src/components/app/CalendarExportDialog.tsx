import { useState } from "react";
import { toast } from "sonner";
import FormField from "@/components/app/FormField";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { formatCount, t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import {
  DEFAULT_REMINDER, defaultUntil, LESSON_REMINDERS, MAX_DAYS, reminderFromKey, reminderKey, type LessonReminder,
} from "@/lib/calendarExport";
import { addDays } from "@/lib/schedule";
import type { Exam } from "@/lib/types";

function reminderLabel(r: LessonReminder): string {
  if (r === null) return t("calendar.reminderNone");
  return r === 60 ? t("calendar.reminderHour") : t("calendar.reminderMinutes", { n: r });
}

/** «Експорт у календар»: what to put in the .ics file, then how to add it to Google or Apple Calendar. */
export default function CalendarExportDialog({
  today, exams, onClose,
}: { today: string; exams: readonly Exam[] | undefined; onClose: () => void }) {
  const hasSession = (exams ?? []).some((e) => e.status === "active" && e.startsAt);
  const [lessons, setLessons] = useState(true);
  const [session, setSession] = useState(hasSession);
  const [reminder, setReminder] = useState<LessonReminder>(DEFAULT_REMINDER);
  const [until, setUntil] = useState(() => defaultUntil(today, exams));
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState<number | null>(null);

  const maxDate = addDays(today, MAX_DAYS);
  const untilOk = !lessons || (/^\d{4}-\d{2}-\d{2}$/.test(until) && until >= today && until <= maxDate);
  const canSave = (lessons || session) && untilOk && !busy;

  async function save() {
    setBusy(true);
    try {
      const n = await api.exportCalendar({ lessons, session, lessonReminder: lessons ? reminder : null, until: lessons ? until : today });
      if (n !== null) {
        setSaved(n);
        toast.success(t("calendar.saved", { events: formatCount(n, "calendarEvents") }));
      }
    } catch (e) {
      toast.error(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="max-h-[92vh] overflow-y-auto sm:max-w-md" aria-describedby={undefined}>
        <DialogHeader>
          <DialogTitle>{t("calendar.title")}</DialogTitle>
          {saved === null && <p className="text-sm text-muted-foreground">{t("calendar.hint")}</p>}
        </DialogHeader>

        {saved === null ? (
          <form
            id="calendar-export"
            className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-4"
            onSubmit={(e) => { e.preventDefault(); if (canSave) save(); }}
          >
            <fieldset className="grid gap-2">
              <legend className="mb-2 text-sm font-medium">{t("calendar.what")}</legend>
              <label className="flex cursor-pointer items-center gap-3 text-sm">
                <Checkbox checked={lessons} onCheckedChange={(v) => setLessons(v === true)} />
                {t("calendar.lessons")}
              </label>
              <label className="flex cursor-pointer items-start gap-3 text-sm">
                <Checkbox className="mt-0.5" checked={session} onCheckedChange={(v) => setSession(v === true)} />
                <span className="min-w-0">
                  <span className="block">{t("calendar.session")}</span>
                  <span className="block text-xs text-muted-foreground">{t("calendar.sessionHint")}</span>
                </span>
              </label>
            </fieldset>
            {lessons && (
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 [&>*]:min-w-0">
                <FormField label={t("calendar.reminder")}>
                  <Select value={reminderKey(reminder)} onValueChange={(k) => setReminder(reminderFromKey(k))}>
                    <SelectTrigger className="w-full"><SelectValue /></SelectTrigger>
                    <SelectContent>
                      {LESSON_REMINDERS.map((r) => (
                        <SelectItem key={reminderKey(r)} value={reminderKey(r)}>{reminderLabel(r)}</SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </FormField>
                <FormField label={t("calendar.until")} htmlFor="calendar-until">
                  <Input
                    id="calendar-until" type="date" required min={today} max={maxDate}
                    value={until} onChange={(e) => setUntil(e.target.value)} aria-invalid={!untilOk}
                  />
                </FormField>
                <p className="text-xs text-muted-foreground sm:col-span-2">
                  {untilOk ? t("calendar.untilHint") : <span className="text-destructive">{t("calendar.untilBad")}</span>}
                </p>
              </div>
            )}
          </form>
        ) : (
          <div className="grid gap-3 text-sm">
            <p className="font-medium">{t("calendar.howTo")}</p>
            <section className="rounded-md border p-3">
              <p className="mb-1 font-medium">{t("calendar.appleTitle")}</p>
              <p className="text-muted-foreground">{t("calendar.apple")}</p>
            </section>
            <section className="rounded-md border p-3">
              <p className="mb-1 font-medium">{t("calendar.googleTitle")}</p>
              <ol className="list-decimal space-y-1 pl-5 text-muted-foreground">
                <li>{t("calendar.google1")}</li>
                <li>{t("calendar.google2")}</li>
              </ol>
            </section>
            <p className="text-muted-foreground">{t("calendar.snapshot")}</p>
          </div>
        )}

        <DialogFooter>
          {saved === null ? (
            <>
              <Button type="button" variant="outline" onClick={onClose}>{t("common.cancel")}</Button>
              <Button type="submit" form="calendar-export" disabled={!canSave}>{t("calendar.save")}</Button>
            </>
          ) : (
            <Button type="button" onClick={onClose}>{t("calendar.done")}</Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
