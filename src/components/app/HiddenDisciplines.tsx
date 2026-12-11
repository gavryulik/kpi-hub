import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { electivesRequested, scheduleChanged } from "@/lib/events";
import { reportImport } from "@/lib/scheduleSync";
import { useElectives } from "@/lib/useElectives";

/** «Приховані дисципліни» in the settings: every decision can be taken back. */
export default function HiddenDisciplines() {
  const electives = useElectives();
  if (!electives) return null;

  async function show(name: string) {
    try {
      const report = await api.setDisciplineHidden(name, false);
      if (report) reportImport(report, false);
      scheduleChanged.emit();
      toast.success(t("electives.shownToast"));
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  return (
    <div className="grid gap-3">
      {electives.hidden.length === 0 ? (
        <p className="text-[13px] text-muted-foreground">{t("electives.none")}</p>
      ) : (
        <ul className="divide-y rounded-lg border">
          {electives.hidden.map((name) => (
            <li key={name} className="flex items-center gap-3 px-3 py-2">
              <span className="min-w-0 flex-1 truncate text-[13px]" title={name}>{name}</span>
              <Button size="sm" variant="ghost" onClick={() => show(name)}>{t("electives.show")}</Button>
            </li>
          ))}
        </ul>
      )}
      {electives.all.length > 0 && (
        <Button variant="outline" className="justify-self-start" onClick={() => electivesRequested.emit("all")}>
          {t("electives.chooseAgain")}
        </Button>
      )}
    </div>
  );
}
