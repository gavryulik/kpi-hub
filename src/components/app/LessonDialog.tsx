import { subjectFill } from "@/lib/color";
import { EyeOff, Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { useConfirm } from "@/components/app/ConfirmProvider";
import FormDialog from "@/components/app/FormDialog";
import FormField from "@/components/app/FormField";
import KindPill from "@/components/app/KindPill";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { scheduleChanged } from "@/lib/events";
import { isValidUrl, lessonEnd, suggestShortName, suggestSubjectName } from "@/lib/schedule";
import { useSubjects } from "@/lib/subjects";
import type { Lesson } from "@/lib/types";
import SubjectForm from "@/pages/Subjects/SubjectForm";

const NONE = "none";

/** Room, link and subject binding for a class; manual classes can also be edited or deleted. */
export default function LessonDialog({
  lesson, onClose, onEditManual,
}: { lesson: Lesson; onClose: () => void; onEditManual?: (l: Lesson) => void }) {
  const { subjects, reload: reloadSubjects } = useSubjects();
  const confirm = useConfirm();
  const [room, setRoom] = useState(lesson.room ?? "");
  const [url, setUrl] = useState(lesson.url ?? "");
  const [subjectId, setSubjectId] = useState(lesson.subjectId ? String(lesson.subjectId) : NONE);
  const [creating, setCreating] = useState(false);
  const [busy, setBusy] = useState(false);
  const urlBad = url.trim() !== "" && !isValidUrl(url);

  async function save() {
    setBusy(true);
    try {
      await api.setLessonOverride(lesson.lessonKey, room.trim() || null, url.trim() || null);
      const sid = subjectId === NONE ? null : Number(subjectId);
      if (sid !== lesson.subjectId) await api.bindDiscipline(lesson.name, sid);
      scheduleChanged.emit();
      toast.success(t("schedule.lessonSaved"));
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
      setBusy(false);
    }
  }

  /** «Це не моя пара»: hides the whole discipline, keeps the subject and its data. */
  async function notMine() {
    try {
      const works = await api.disciplineWorks(lesson.name);
      const warning = works > 0 ? ` ${t("electives.notMineWorks", { count: works })}` : "";
      const ok = await confirm({
        title: t("electives.notMineTitle", { name: lesson.name }),
        description: t("electives.notMineText") + warning,
        confirmLabel: t("electives.notMine"),
      });
      if (!ok) return;
      await api.setDisciplineHidden(lesson.name, true);
      scheduleChanged.emit();
      toast.success(t("electives.hiddenToast"));
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  async function remove() {
    if (!(await confirm({ title: t("confirm.deleteLesson", { name: lesson.name }), destructive: true }))) return;
    try {
      await api.deleteManualLesson(lesson.id);
      scheduleChanged.emit();
      toast.success(t("common.deleted"));
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  if (creating) {
    return (
      <SubjectForm
        initial={{ name: suggestSubjectName(lesson.name), shortName: suggestShortName(lesson.name) }}
        onClose={() => setCreating(false)}
        onSaved={async (s) => {
          setCreating(false);
          setSubjectId(String(s.id));
          try {
            await api.bindDiscipline(lesson.name, s.id);
            scheduleChanged.emit();
          } catch (e) {
            toast.error(errorMessage(e));
          }
          reloadSubjects();
        }}
      />
    );
  }

  return (
    <FormDialog
      title={lesson.name}
      description={
        <span className="flex flex-wrap items-center gap-2">
          <KindPill kind={lesson.kind} />
          <span className="tabular-nums">{lesson.start}-{lessonEnd(lesson.start)}</span>
          {lesson.lecturer && <span>{lesson.lecturer}</span>}
        </span>
      }
      onClose={onClose}
      onSubmit={save}
      busy={busy}
      canSubmit={!urlBad}
      extraActions={
        lesson.source !== "manual" ? (
          <Button type="button" variant="ghost" onClick={notMine}>
            <EyeOff /> {t("electives.notMine")}
          </Button>
        ) : (
          <>
            <Button type="button" variant="ghost" size="icon" aria-label={t("common.delete")} onClick={remove}>
              <Trash2 className="text-destructive" />
            </Button>
            {onEditManual && (
              <Button type="button" variant="ghost" onClick={() => onEditManual(lesson)}>{t("schedule.editLesson")}</Button>
            )}
          </>
        )
      }
    >
      <div className="grid grid-cols-[8rem_minmax(0,1fr)] gap-3">
        <FormField label={t("schedule.room")} htmlFor="ls-room">
          <Input id="ls-room" placeholder={t("schedule.roomPlaceholder")} value={room} onChange={(e) => setRoom(e.target.value)} />
        </FormField>
        <FormField label={t("schedule.url")} htmlFor="ls-url">
          <Input
            id="ls-url" type="url" inputMode="url" placeholder={t("schedule.urlPlaceholder")}
            aria-invalid={urlBad || undefined} value={url} onChange={(e) => setUrl(e.target.value)}
          />
        </FormField>
      </div>
      {urlBad && <p className="-mt-2 text-xs text-destructive">{t("schedule.urlInvalid")}</p>}
      <FormField label={t("schedule.subject")}>
        <div className="flex min-w-0 gap-2">
          <Select value={subjectId} onValueChange={setSubjectId}>
            <SelectTrigger className="min-w-0 flex-1"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value={NONE}>{t("schedule.noSubject")}</SelectItem>
              {subjects.map((s) => (
                <SelectItem key={s.id} value={String(s.id)}>
                  <span className="size-2 shrink-0 rounded-[2px]" style={{ background: subjectFill(s.color) }} />
                  <span className="truncate">{s.name}</span>
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          {subjectId === NONE && (
            <Button type="button" variant="outline" onClick={() => setCreating(true)}>
              <Plus /> {t("schedule.createSubject")}
            </Button>
          )}
        </div>
        <p className="text-xs text-muted-foreground">
          {t("schedule.subjectHint")}
          {lesson.subjectId !== null && subjectId === NONE && <> {t("schedule.import.noSubjectHint")}</>}
        </p>
      </FormField>
    </FormDialog>
  );
}
