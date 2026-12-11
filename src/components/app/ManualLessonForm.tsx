import { useState } from "react";
import { toast } from "sonner";
import FormDialog from "@/components/app/FormDialog";
import FormField from "@/components/app/FormField";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { t, type TextKey } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { scheduleChanged } from "@/lib/events";
import { lessonEnd, STANDARD_SLOTS } from "@/lib/schedule";
import { LESSON_KINDS, type Lesson, type LessonKind } from "@/lib/types";

const CUSTOM = "custom";
const DAYS = [1, 2, 3, 4, 5, 6, 7];
type WeeksChoice = "1" | "2" | "both";

/** Create (one or both weeks) or edit a manual class. */
export default function ManualLessonForm({
  lesson, onClose,
}: { lesson?: Lesson; onClose: () => void }) {
  const [weeks, setWeeks] = useState<WeeksChoice>(lesson ? (String(lesson.week) as WeeksChoice) : "both");
  const [day, setDay] = useState(String(lesson?.day ?? 1));
  const initialSlot = lesson ? (STANDARD_SLOTS.includes(lesson.start) ? lesson.start : CUSTOM) : STANDARD_SLOTS[0];
  const [slot, setSlot] = useState(initialSlot);
  const [customTime, setCustomTime] = useState(lesson?.start ?? "08:30");
  const [name, setName] = useState(lesson?.name ?? "");
  const [kind, setKind] = useState<LessonKind>(lesson?.kind ?? "lec");
  const [lecturer, setLecturer] = useState(lesson?.lecturer ?? "");
  const [busy, setBusy] = useState(false);

  async function submit() {
    setBusy(true);
    const input = {
      day: Number(day),
      start: slot === CUSTOM ? customTime : slot,
      name: name.trim(),
      kind,
      lecturer: lecturer.trim() || null,
    };
    try {
      if (lesson) await api.updateManualLesson(lesson.id, input);
      else await api.createManualLessons(input, weeks === "both" ? [1, 2] : [Number(weeks) as 1 | 2]);
      scheduleChanged.emit();
      toast.success(t("schedule.lessonSaved"));
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
      setBusy(false);
    }
  }

  return (
    <FormDialog
      title={lesson ? t("schedule.editLesson") : t("schedule.newLesson")}
      onClose={onClose} onSubmit={submit} busy={busy}
      canSubmit={!!name.trim() && (slot !== CUSTOM || !!customTime)}
    >
      <FormField label={t("schedule.name")} htmlFor="ml-name">
        <Input id="ml-name" autoFocus value={name} onChange={(e) => setName(e.target.value)} />
      </FormField>
      <div className="grid grid-cols-2 gap-3 [&>*]:min-w-0">
        <FormField label={t("schedule.kind")}>
          <Select value={kind} onValueChange={(v) => setKind(v as LessonKind)}>
            <SelectTrigger className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>
              {LESSON_KINDS.map((k) => <SelectItem key={k} value={k}>{t(`schedule.kinds.${k}`)}</SelectItem>)}
            </SelectContent>
          </Select>
        </FormField>
        <FormField label={t("schedule.weeks")}>
          <Select value={weeks} onValueChange={(v) => setWeeks(v as WeeksChoice)} disabled={!!lesson}>
            <SelectTrigger className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value="both">{t("schedule.weeksBoth")}</SelectItem>
              <SelectItem value="1">{t("schedule.week1")}</SelectItem>
              <SelectItem value="2">{t("schedule.week2")}</SelectItem>
            </SelectContent>
          </Select>
        </FormField>
      </div>
      <div className="grid grid-cols-2 gap-3 [&>*]:min-w-0">
        <FormField label={t("schedule.day")}>
          <Select value={day} onValueChange={setDay}>
            <SelectTrigger className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>
              {DAYS.map((d) => <SelectItem key={d} value={String(d)}>{t(`schedule.days.d${d}` as TextKey)}</SelectItem>)}
            </SelectContent>
          </Select>
        </FormField>
        <FormField label={t("schedule.start")}>
          <Select value={slot} onValueChange={setSlot}>
            <SelectTrigger className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>
              {STANDARD_SLOTS.map((s) => (
                <SelectItem key={s} value={s}>
                  <span className="tabular-nums">{s}-{lessonEnd(s)}</span>
                </SelectItem>
              ))}
              <SelectItem value={CUSTOM}>{t("schedule.customTime")}</SelectItem>
            </SelectContent>
          </Select>
        </FormField>
      </div>
      {slot === CUSTOM && (
        <FormField label={t("schedule.customTime")} htmlFor="ml-time">
          <Input id="ml-time" type="time" value={customTime} onChange={(e) => setCustomTime(e.target.value)} />
        </FormField>
      )}
      <FormField label={t("schedule.lecturer")} hint={t("common.optional")} htmlFor="ml-lect">
        <Input id="ml-lect" value={lecturer} onChange={(e) => setLecturer(e.target.value)} />
      </FormField>
    </FormDialog>
  );
}
