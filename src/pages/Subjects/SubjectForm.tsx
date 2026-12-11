import { onColor } from "@/lib/color";
import { PALETTE } from "@/lib/palette";
import { Check } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import FormDialog from "@/components/app/FormDialog";
import FormField from "@/components/app/FormField";
import SubjectTile from "@/components/app/SubjectTile";
import { Input } from "@/components/ui/input";
import { t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import type { Subject } from "@/lib/types";

// Same palette as the automatic import (src-tauri/src/schedule/import.rs).

export default function SubjectForm({
  subject, initial, onClose, onSaved,
}: {
  subject?: Subject;
  /** Prefill for a new subject (e.g. created from the schedule). */
  initial?: { name: string; shortName: string };
  onClose: () => void;
  onSaved: (s: Subject) => void;
}) {
  const [name, setName] = useState(subject?.name ?? initial?.name ?? "");
  const [shortName, setShortName] = useState(subject?.shortName ?? initial?.shortName ?? "");
  const [teachers, setTeachers] = useState(subject?.teachers.join(", ") ?? "");
  const [color, setColor] = useState(subject?.color ?? PALETTE[0]);
  const [busy, setBusy] = useState(false);

  async function submit() {
    setBusy(true);
    const input = {
      name: name.trim(),
      shortName: shortName.trim() || null,
      teachers: teachers.split(",").map((x) => x.trim()).filter(Boolean),
      color,
      links: subject?.links ?? [],
    };
    try {
      const saved = subject ? await api.updateSubject(subject.id, input) : await api.createSubject(input);
      toast.success(t("common.saved"));
      onSaved(saved);
    } catch (err) {
      toast.error(errorMessage(err));
      setBusy(false);
    }
  }

  return (
    <FormDialog
      title={subject ? t("subjects.editTitle") : t("subjects.newTitle")}
      onClose={onClose} onSubmit={submit} busy={busy} canSubmit={!!name.trim()}
    >
      <div className="flex items-end gap-3">
        <SubjectTile subject={{ name: name || "?", shortName: shortName || null, color }} className="size-10" />
        <div className="flex-1">
          <FormField label={t("subjects.name")} htmlFor="s-name">
            <Input id="s-name" autoFocus value={name} onChange={(e) => setName(e.target.value)} />
          </FormField>
        </div>
      </div>
      <FormField label={t("subjects.shortName")} hint={t("common.optional")} htmlFor="s-short">
        <Input id="s-short" value={shortName} maxLength={10} onChange={(e) => setShortName(e.target.value)} />
      </FormField>
      <FormField label={t("subjects.teachers")} hint={t("subjects.teachersHint")} htmlFor="s-teachers">
        <Input id="s-teachers" value={teachers} onChange={(e) => setTeachers(e.target.value)} />
      </FormField>
      <FormField label={t("subjects.color")}>
        <div className="flex flex-wrap gap-2">
          {PALETTE.map((c) => (
            <button
              key={c} type="button" aria-label={c} aria-pressed={color === c} onClick={() => setColor(c)}
              className="grid size-7 place-items-center rounded-full outline-none ring-offset-2 ring-offset-background transition-transform hover:scale-110 focus-visible:ring-2 focus-visible:ring-ring"
              style={{ background: c }}
            >
              {color === c && <Check className="size-4" style={{ color: onColor(c) }} strokeWidth={3} />}
            </button>
          ))}
        </div>
      </FormField>
    </FormDialog>
  );
}
