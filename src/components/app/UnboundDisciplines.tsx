import { subjectFill } from "@/lib/color";
import { ChevronDown, Link2, Plus } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { formatCount, t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { scheduleChanged } from "@/lib/events";
import { suggestShortName, suggestSubjectName } from "@/lib/schedule";
import { useSubjects } from "@/lib/subjects";
import SubjectForm from "@/pages/Subjects/SubjectForm";

/** Disciplines from the schedule without a subject: create one from the schedule or bind to an existing one. */
export default function UnboundDisciplines({ names }: { names: string[] }) {
  const { subjects, reload } = useSubjects();
  const [open, setOpen] = useState(false);
  const [creating, setCreating] = useState<string | null>(null);

  async function bind(discipline: string, subjectId: number) {
    try {
      await api.bindDiscipline(discipline, subjectId);
      scheduleChanged.emit();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  if (names.length === 0) return null;
  return (
    <div className="mb-6 rounded-xl border bg-card">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-expanded={open}
        className="flex w-full items-center gap-3 px-4 py-3 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-xl"
      >
        <Link2 className="size-4 text-muted-foreground" />
        <span className="flex-1">
          <span className="text-sm font-medium">{t("schedule.unbound", { count: formatCount(names.length, "disciplines") })}</span>
          <span className="block text-xs text-muted-foreground">{t("schedule.unboundHint")}</span>
        </span>
        <ChevronDown className={`size-4 text-muted-foreground transition-transform ${open ? "rotate-180" : ""}`} />
      </button>
      {open && (
        <ul className="border-t">
          {names.map((n) => (
            <li key={n} className="flex items-center gap-2 border-b px-4 py-2 last:border-b-0">
              <span className="min-w-0 flex-1 truncate text-[13px]">{n}</span>
              {subjects.length > 0 && (
                <DropdownMenu modal={false}>
                  <DropdownMenuTrigger asChild>
                    <Button variant="ghost" size="sm">{t("schedule.bindTo")} <ChevronDown /></Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end" className="w-56">
                    {subjects.map((s) => (
                      <DropdownMenuItem key={s.id} onSelect={() => bind(n, s.id)}>
                        <span className="size-2 shrink-0 rounded-[2px]" style={{ background: subjectFill(s.color) }} />
                        {s.name}
                      </DropdownMenuItem>
                    ))}
                  </DropdownMenuContent>
                </DropdownMenu>
              )}
              <Button variant="outline" size="sm" onClick={() => setCreating(n)}>
                <Plus /> {t("schedule.createSubjectShort")}
              </Button>
            </li>
          ))}
        </ul>
      )}
      {creating && (
        <SubjectForm
          initial={{ name: suggestSubjectName(creating), shortName: suggestShortName(creating) }}
          onClose={() => setCreating(null)}
          onSaved={async (s) => {
            const d = creating;
            setCreating(null);
            reload();
            await bind(d, s.id);
          }}
        />
      )}
    </div>
  );
}
