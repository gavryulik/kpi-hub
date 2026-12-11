import { subjectFill } from "@/lib/color";
import { useState } from "react";
import { toast } from "sonner";
import FormDialog from "@/components/app/FormDialog";
import FormField from "@/components/app/FormField";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { isoToKyiv, kyivToIso } from "@/lib/date";
import { useSubjects } from "@/lib/subjects";
import type { DeadlineItem } from "@/lib/types";

const NONE = "none";

/** Quick form for manual deadlines: title, subject, date/time. */
export default function QuickDeadlineForm({
  item, defaultSubjectId, onClose, onSaved,
}: { item?: DeadlineItem; defaultSubjectId?: number | null; onClose: () => void; onSaved: () => void }) {
  const { subjects } = useSubjects();
  const init = isoToKyiv(item?.dueAt ?? new Date().toISOString());
  const [title, setTitle] = useState(item?.title ?? "");
  const [subjectId, setSubjectId] = useState(String(item?.subjectId ?? defaultSubjectId ?? NONE));
  const [date, setDate] = useState(init.date);
  const [time, setTime] = useState(item ? init.time : "23:59");
  const [busy, setBusy] = useState(false);

  async function submit() {
    setBusy(true);
    const input = {
      title: title.trim(),
      subjectId: subjectId === NONE ? null : Number(subjectId),
      dueAt: kyivToIso(date, time || "23:59"),
    };
    try {
      if (item) await api.updateDeadline(item.id, input);
      else await api.createDeadline(input);
      toast.success(t("common.saved"));
      onSaved();
    } catch (err) {
      toast.error(errorMessage(err));
      setBusy(false);
    }
  }

  return (
    <FormDialog
      title={item ? t("deadlines.editTitle") : t("deadlines.newTitle")}
      onClose={onClose} onSubmit={submit} busy={busy} canSubmit={!!title.trim() && !!date}
    >
      <FormField label={t("deadlines.name")} htmlFor="dl-title">
        <Input id="dl-title" autoFocus value={title} onChange={(e) => setTitle(e.target.value)} />
      </FormField>
      <FormField label={t("deadlines.subject")}>
        <Select value={subjectId} onValueChange={setSubjectId}>
          <SelectTrigger className="w-full"><SelectValue /></SelectTrigger>
          <SelectContent>
            <SelectItem value={NONE}>{t("deadlines.noSubject")}</SelectItem>
            {subjects.map((s) => (
              <SelectItem key={s.id} value={String(s.id)}>
                <span className="size-2 shrink-0 rounded-[2px]" style={{ background: subjectFill(s.color) }} />
                {s.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </FormField>
      <div className="grid grid-cols-2 gap-3 [&>*]:min-w-0">
        <FormField label={t("deadlines.date")} htmlFor="dl-date">
          <Input id="dl-date" required type="date" value={date} onChange={(e) => setDate(e.target.value)} />
        </FormField>
        <FormField label={t("deadlines.time")} htmlFor="dl-time">
          <Input id="dl-time" required type="time" value={time} onChange={(e) => setTime(e.target.value)} />
        </FormField>
      </div>
    </FormDialog>
  );
}
