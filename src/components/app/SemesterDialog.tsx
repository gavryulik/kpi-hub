import { TriangleAlert } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { t } from "@/i18n/uk";
import { formatDate } from "@/lib/date";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { canStartAfresh, freshDefault, initialArchive, rowDetails, startInput, termKey, type FreshChoice } from "@/lib/semester";
import type { SemesterProposal, SemesterRow, SemesterStart } from "@/lib/types";

/**
 * «Схоже, почався новий семестр» (opened by itself after a refresh) and «Почати новий семестр»
 * (from «Налаштування»): which subjects go to «Архів». Nothing is deleted.
 */
export default function SemesterDialog({
  proposal: p, busy, onStart, onLater, onClose,
}: {
  proposal: SemesterProposal;
  busy: boolean;
  onStart: (input: SemesterStart) => void;
  /** «Не зараз» (the automatic window) or «Скасувати». */
  onLater: () => void;
  onClose: () => void;
}) {
  const [picked, setPicked] = useState<number[]>(() => initialArchive(p));
  const [closing, setClosing] = useState(termKey(p.closing));
  const [fresh, setFresh] = useState<FreshChoice>({});
  const toggle = (id: number, on: boolean) => setPicked((x) => (on ? [...x, id] : x.filter((y) => y !== id)));
  const input = startInput(p, closing, picked, fresh);
  const setAfresh = (r: SemesterRow, on: boolean) =>
    setFresh((f) => {
      const next = { ...f };
      if (on) next[r.id] = freshDefault(r);
      else delete next[r.id];
      return next;
    });

  // a continuing subject: as it is, or afresh (the old one to the archive, its rules copied)
  const continuingRow = (r: SemesterRow) => (
    <li key={r.id} className="grid gap-2 px-3 py-2.5 text-sm">
      <div className="flex items-start gap-3">
        <span className="min-w-0 flex-1">
          <span className="block break-words font-medium">{r.name}</span>
          <span className="block text-xs text-muted-foreground">{rowDetails(r)}</span>
        </span>
        {r.yearly && <span className="shrink-0 rounded-md bg-muted px-2 py-0.5 text-xs text-muted-foreground">{t("semester.yearly")}</span>}
      </div>
      {canStartAfresh(r) && (
        <>
          <Tabs value={fresh[r.id] ? "fresh" : "keep"} onValueChange={(v) => setAfresh(r, v === "fresh")}>
            <TabsList aria-label={r.name}>
              <TabsTrigger value="keep">{t("semester.keep")}</TabsTrigger>
              <TabsTrigger value="fresh">{t("semester.fresh")}</TabsTrigger>
            </TabsList>
          </Tabs>
          {fresh[r.id] && (
            <div className="grid gap-1.5">
              <p className="text-xs text-muted-foreground">{t("semester.freshHint")}</p>
              <label className="flex items-center gap-2 text-sm">
                <Checkbox
                  checked={fresh[r.id].copyRso} disabled={!r.hasRso}
                  onCheckedChange={(v) => setFresh((f) => ({ ...f, [r.id]: { copyRso: v === true } }))}
                />
                {t("semester.copyRso")}
                {!r.hasRso && <span className="text-xs text-muted-foreground">{t("semester.noRsoToCopy")}</span>}
              </label>
            </div>
          )}
        </>
      )}
    </li>
  );

  const list = (rows: SemesterRow[], tickable: boolean) => (
    <ul className="divide-y rounded-lg border">
      {rows.map((r) => {
        const id = `semester-${r.id}`;
        return (
          <li key={r.id}>
            <label htmlFor={tickable ? id : undefined} className={`flex items-start gap-3 px-3 py-2.5 text-sm ${tickable ? "cursor-pointer hover:bg-accent/40" : ""}`}>
              {tickable && <Checkbox id={id} className="mt-0.5" checked={picked.includes(r.id)} onCheckedChange={(v) => toggle(r.id, v === true)} />}
              <span className="min-w-0 flex-1">
                <span className="block break-words font-medium">{r.name}</span>
                <span className="block text-xs text-muted-foreground">{rowDetails(r)}</span>
              </span>
              {r.yearly && <span className="shrink-0 rounded-md bg-muted px-2 py-0.5 text-xs text-muted-foreground">{t("semester.yearly")}</span>}
            </label>
          </li>
        );
      })}
    </ul>
  );

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="max-h-[92vh] grid-cols-[minmax(0,1fr)] overflow-y-auto sm:max-w-lg" aria-describedby={undefined}>
        <DialogHeader>
          <DialogTitle>{p.auto ? t("semester.autoTitle") : t("semester.title")}</DialogTitle>
          <p className="text-sm text-muted-foreground">{p.auto ? t("semester.autoIntro") : t("semester.intro")}</p>
        </DialogHeader>

        <div className="grid gap-1.5">
          <Label htmlFor="semester-closing">{t("semester.closing")}</Label>
          <Select value={closing} onValueChange={setClosing}>
            <SelectTrigger id="semester-closing" className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>
              {p.options.map((o) => <SelectItem key={termKey(o)} value={termKey(o)}>{o.label}</SelectItem>)}
            </SelectContent>
          </Select>
        </div>

        {p.sessionOngoing && p.lastExam && (
          <p className="flex items-start gap-2 rounded-lg border border-warning/40 bg-warning/12 p-3 text-sm text-warning">
            <TriangleAlert className="mt-0.5 size-4 shrink-0" />
            {t("semester.sessionWarning", { date: formatDate(p.lastExam) })}
          </p>
        )}

        <section className="grid gap-2">
          <h3 className="text-[13px] font-medium text-muted-foreground">{t("semester.gone")}</h3>
          {p.gone.length > 0 ? list(p.gone, true) : <p className="text-sm text-muted-foreground">{t("semester.noneGone")}</p>}
        </section>

        {p.continuing.length > 0 && (
          <section className="grid gap-2">
            <h3 className="text-[13px] font-medium text-muted-foreground">{t("semester.continuing")}</h3>
            <p className="text-xs text-muted-foreground">{t("semester.continuingHint")}</p>
            <ul className="divide-y rounded-lg border">{p.continuing.map(continuingRow)}</ul>
          </section>
        )}

        {!p.auto && p.other.length > 0 && (
          <section className="grid gap-2">
            <h3 className="text-[13px] font-medium text-muted-foreground">{t("semester.other")}</h3>
            <p className="text-xs text-muted-foreground">{t("semester.otherHint")}</p>
            {list(p.other, true)}
          </section>
        )}

        <DialogFooter>
          <Button variant="outline" onClick={onLater} disabled={busy}>{p.auto ? t("semester.later") : t("common.cancel")}</Button>
          <Button onClick={() => onStart(input)} disabled={busy}>
            {input.archive.length + input.fresh.length > 0
              ? t("semester.toArchive", { count: input.archive.length + input.fresh.length })
              : t("semester.start")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
