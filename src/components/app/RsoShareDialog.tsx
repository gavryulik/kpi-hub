import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { ClipboardCopy, Download } from "lucide-react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { formatCount, t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { canPick, initialPicks, orderedPicks, pickAll, shareFileName } from "@/lib/rsoShare";
import { useSubjects } from "@/lib/subjects";
import type { RsoCandidate } from "@/lib/types";

type Mode = "one" | "many";

/** «Поділитися РСО»: this subject or several at once, as a code for a chat or a file. Only the rules travel. */
export default function RsoShareDialog({ subjectId, combined, onClose }: { subjectId: number; combined: boolean; onClose: () => void }) {
  const { subjects } = useSubjects();
  const [mode, setMode] = useState<Mode>("one");
  const [candidates, setCandidates] = useState<RsoCandidate[] | null>(null);
  const [picked, setPicked] = useState<number[]>([]);
  const [group, setGroup] = useState("");

  useEffect(() => {
    if (mode !== "many" || candidates) return;
    Promise.all([api.rsoShareCandidates(), api.getProfile()])
      .then(([list, profile]) => {
        setCandidates(list);
        setPicked(initialPicks(list, subjectId));
        setGroup(profile.group);
      })
      .catch((e) => toast.error(errorMessage(e)));
  }, [mode, candidates, subjectId]);

  const ids = candidates ? orderedPicks(candidates, picked) : [];
  const hidden = candidates ? subjects.length - candidates.length : 0;

  async function copy() {
    try {
      const out = mode === "one" ? await api.exportRso(subjectId) : await api.exportRsoMany(ids);
      await writeText(out.code);
      toast.success(t("rso.codeCopied"));
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  async function save() {
    try {
      const saved = mode === "one" ? await api.saveRsoFile(subjectId) : await api.saveRsoManyFile(ids, shareFileName(group, ids.length));
      if (!saved) return;
      toast.success(t("rso.fileSaved"));
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  const togglePick = (id: number, on: boolean) => setPicked((p) => (on ? [...p, id] : p.filter((x) => x !== id)));
  const disabled = mode === "many" && ids.length === 0;

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="max-h-[92vh] grid-cols-[minmax(0,1fr)] overflow-y-auto sm:max-w-md" aria-describedby={undefined}>
        <DialogHeader>
          <DialogTitle>{t("rso.share")}</DialogTitle>
          <p className="text-sm text-muted-foreground">{t("rso.shareHint")}</p>
        </DialogHeader>
        <Tabs value={mode} onValueChange={(v) => setMode(v as Mode)}>
          <TabsList>
            <TabsTrigger value="one">{t("rso.onlyThis")}</TabsTrigger>
            <TabsTrigger value="many">{t("rso.many")}</TabsTrigger>
          </TabsList>
        </Tabs>
        {mode === "one" && combined && <p className="text-sm text-muted-foreground">{t("rso.shareCombined")}</p>}
        {mode === "many" && candidates && (
          <div className="grid min-w-0 gap-2">
            <p className="text-sm text-muted-foreground">{t("rso.manyHint")}</p>
            {candidates.length === 0 ? (
              <p className="rounded-lg border p-3 text-sm text-muted-foreground">{t("rso.noCandidates")}</p>
            ) : (
              <>
                <div className="flex items-center justify-between gap-2">
                  <span className="text-sm text-muted-foreground">{t("rso.picked", { count: formatCount(ids.length, "subjectsCount") })}</span>
                  <div className="flex gap-1">
                    <Button variant="ghost" size="sm" onClick={() => setPicked(pickAll(candidates))}>{t("rso.selectAll")}</Button>
                    <Button variant="ghost" size="sm" onClick={() => setPicked([])}>{t("rso.selectNone")}</Button>
                  </div>
                </div>
                <ul className="max-h-72 divide-y overflow-y-auto rounded-lg border">
                  {candidates.map((c) => {
                    const can = canPick(c);
                    const id = `rso-pick-${c.subjectId}`;
                    return (
                      <li key={c.subjectId}>
                        <label htmlFor={id} className={`flex min-w-0 items-center gap-3 px-3 py-2 text-sm ${can ? "cursor-pointer" : "opacity-60"}`}>
                          <Checkbox id={id} disabled={!can} checked={can && picked.includes(c.subjectId)} onCheckedChange={(v) => togglePick(c.subjectId, v === true)} />
                          <span className="min-w-0 flex-1 truncate" title={c.name}>{c.name}</span>
                          {!can && (
                            <span className="shrink-0 text-xs text-muted-foreground">
                              {t(c.state === "combined" ? "rso.combinedOnly" : c.state === "yearly" ? "rso.yearlyOnly" : "rso.incomplete")}
                            </span>
                          )}
                        </label>
                      </li>
                    );
                  })}
                </ul>
              </>
            )}
            {hidden > 0 && <p className="text-xs text-muted-foreground">{t("rso.hiddenNoRso", { count: hidden })}</p>}
          </div>
        )}
        <div className="flex flex-wrap gap-2">
          <Button onClick={copy} disabled={disabled}><ClipboardCopy /> {t("rso.copyCode")}</Button>
          <Button variant="outline" onClick={save} disabled={disabled}><Download /> {t("rso.saveFile")}</Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
