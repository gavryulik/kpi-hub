import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { Check, ClipboardCopy, FileUp } from "lucide-react";
import { useEffect, useRef, useState, type DragEvent } from "react";
import { toast } from "sonner";
import BetaBadge from "@/components/app/BetaBadge";
import { useConfirm } from "@/components/app/ConfirmProvider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Textarea } from "@/components/ui/textarea";
import { formatCount, formatNumber, t } from "@/i18n/uk";
import { defaultThreshold, syllabusWarning } from "@/lib/grading";
import { api, errorMessage } from "@/lib/api";
import { ExtractError, extractText } from "@/lib/extractText";
import { gradingChanged } from "@/lib/events";
import type { Grading, SyllabusParse } from "@/lib/types";
import { cn } from "@/lib/utils";

function Step({ n, title, hint, children }: { n: number; title: string; hint?: string; children: React.ReactNode }) {
  return (
    <section className="grid gap-2">
      <h3 className="flex items-center gap-2 text-sm font-medium">
        <span className="grid size-5 place-items-center rounded-full bg-primary/10 text-[11px] font-semibold text-brand">{n}</span>
        {title}
      </h3>
      {hint && <p className="-mt-1 text-xs text-muted-foreground">{hint}</p>}
      {children}
    </section>
  );
}

/** РСО from a syllabus: text in → prompt out → the AI's JSON back → preview → apply. */
export default function SyllabusDialog({
  subjectId, hasRso, yearly = false, onClose,
}: { subjectId: number; hasRso: boolean; /** the current rules are «Річний предмет» */ yearly?: boolean; onClose: () => void }) {
  const confirm = useConfirm();
  const [text, setText] = useState("");
  const [fileInfo, setFileInfo] = useState<string | null>(null);
  const [fileError, setFileError] = useState<string | null>(null);
  const [dragging, setDragging] = useState(false);
  const [copied, setCopied] = useState<{ chars: number; tooLong: boolean } | null>(null);
  const [answer, setAnswer] = useState("");
  const [parsed, setParsed] = useState<SyllabusParse | null>(null);
  const [busy, setBusy] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);

  // Check the reply as it is pasted.
  useEffect(() => {
    if (!answer.trim()) return setParsed(null);
    const id = setTimeout(() => api.parseSyllabusResponse(answer).then(setParsed).catch((e) => toast.error(errorMessage(e))), 250);
    return () => clearTimeout(id);
  }, [answer]);

  async function takeFile(file: File | undefined) {
    if (!file) return;
    setFileError(null);
    try {
      const extracted = await extractText(file);
      setText(extracted);
      setCopied(null);
      setFileInfo(t("syllabus.fileRead", { name: file.name, count: formatCount(extracted.length, "characters") }));
    } catch (e) {
      setFileInfo(null);
      setFileError(e instanceof ExtractError ? e.message : t("syllabus.readFailed"));
    }
  }

  const onDrop = (e: DragEvent) => {
    e.preventDefault();
    setDragging(false);
    takeFile(e.dataTransfer.files[0]);
  };

  async function copyPrompt() {
    try {
      const built = await api.buildSyllabusPrompt(text);
      await writeText(built.prompt);
      setCopied({ chars: built.chars, tooLong: built.tooLong });
      toast.success(t("syllabus.copied"));
    } catch (e) {
      toast.error(typeof e === "string" ? e : t("syllabus.copyFailed"));
    }
  }

  async function apply(g: Grading) {
    const ask = syllabusWarning(hasRso, yearly);
    if (ask && !(await confirm(ask))) return;
    setBusy(true);
    try {
      const { createdWorks } = await api.saveGrading(subjectId, g, null, true); // replacing the whole РСО
      gradingChanged.emit();
      toast.success(t("syllabus.applied"), {
        description: createdWorks > 0 ? t("grading.worksCreated", { count: formatCount(createdWorks, "worksAcc") }) : undefined,
      });
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
      setBusy(false);
    }
  }

  const g = parsed?.grading ?? null;

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="max-h-[92vh] overflow-y-auto sm:max-w-3xl" aria-describedby={undefined}>
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            {t("syllabus.title")}
            <BetaBadge />
          </DialogTitle>
          <p className="text-sm text-muted-foreground">{t("syllabus.intro")}</p>
          <p className="text-sm text-warning">{t("syllabus.betaNote")}</p>
        </DialogHeader>

        <Step n={1} title={t("syllabus.step1")} hint={t("syllabus.step1Hint")}>
          <div
            onDragOver={(e) => { e.preventDefault(); setDragging(true); }}
            onDragLeave={() => setDragging(false)}
            onDrop={onDrop}
            className={cn("rounded-lg border border-dashed p-1 transition-colors", dragging && "border-primary bg-primary/5")}
          >
            <Textarea
              rows={6}
              className="border-0 shadow-none focus-visible:ring-0"
              placeholder={t("syllabus.pastePlaceholder")}
              value={text}
              onChange={(e) => { setText(e.target.value); setCopied(null); setFileInfo(null); setFileError(null); }}
            />
            <div className="flex items-center gap-2 px-3 pb-2 text-xs text-muted-foreground">
              <FileUp className="size-3.5" />
              <span>{t("syllabus.dropFile")}</span>
              <button type="button" className="font-medium text-brand hover:underline" onClick={() => fileInput.current?.click()}>
                {t("syllabus.chooseFile")}
              </button>
              <input
                ref={fileInput} type="file" className="hidden"
                accept=".pdf,.docx,.txt,.md,application/pdf"
                onChange={(e) => { takeFile(e.target.files?.[0]); e.target.value = ""; }}
              />
            </div>
          </div>
          {fileInfo && <p className="text-xs text-success">{fileInfo}</p>}
          {fileError && <p className="text-xs text-destructive" role="alert">{fileError}</p>}
        </Step>

        <Step n={2} title={t("syllabus.step2")}>
          <div className="flex flex-wrap items-center gap-3">
            <Button variant="outline" onClick={copyPrompt} disabled={!text.trim()}>
              {copied ? <Check /> : <ClipboardCopy />} {t("syllabus.copyPrompt")}
            </Button>
            {copied && <span className="text-xs text-muted-foreground">{t("syllabus.promptLength", { count: formatCount(copied.chars, "characters") })}</span>}
          </div>
          {copied?.tooLong && (
            <p className="text-xs text-warning">{t("syllabus.promptTooLong", { count: formatCount(copied.chars, "characters") })}</p>
          )}
        </Step>

        <Step n={3} title={t("syllabus.step3")}>
          <Textarea
            rows={6}
            className="font-mono text-xs"
            placeholder={t("syllabus.answerPlaceholder")}
            value={answer}
            onChange={(e) => setAnswer(e.target.value)}
          />
          {parsed && parsed.errors.length > 0 && (
            <div className="rounded-lg border border-destructive/40 bg-destructive/5 p-3 text-sm" role="alert">
              <div className="mb-1 font-medium text-destructive">{t("syllabus.errorsTitle")}</div>
              <ul className="list-disc space-y-1 pl-5 text-destructive">
                {parsed.errors.map((m) => <li key={m}>{m}</li>)}
              </ul>
            </div>
          )}
          {g && parsed && (
            <div className="rounded-lg border bg-card p-3">
              <div className="mb-2 text-[13px] font-medium text-muted-foreground">{t("syllabus.previewTitle")}</div>
              <p className="mb-2 text-sm font-medium">
                {t("syllabus.controlType", { type: t(g.controlType === "credit" ? "grading.control.credit" : "grading.control.exam") })}
              </p>
              <ul className="space-y-1 text-sm">
                {g.items.map((it) => (
                  <li key={it.id} className="flex justify-between gap-3">
                    <span className="truncate">{it.name}</span>
                    <span className="tabular-nums text-muted-foreground">
                      {t("syllabus.previewItem", {
                        name: t(`grading.kinds.${it.kind}`), count: it.count, max: formatNumber(it.maxPoints), total: formatNumber(it.count * it.maxPoints),
                      })}
                    </span>
                  </li>
                ))}
              </ul>
              {g.controlType === "exam" && (
                <p className="mt-3 text-sm">
                  {parsed.autoThreshold
                    ? t("syllabus.thresholdAuto", { value: formatNumber(defaultThreshold(g.items)) })
                    : t("syllabus.thresholdGiven", { value: formatNumber(g.admissionThreshold ?? 0) })}
                </p>
              )}
              <p className="mt-1 text-sm text-muted-foreground">
                {parsed.defaultScale
                  ? t("syllabus.scaleDefault")
                  : `${t("syllabus.scaleGiven")}: ${g.scale.map((b) => `${b.grade} ≥ ${formatNumber(b.min)}`).join(", ")}`}
              </p>
              {parsed.warnings.map((m) => <p key={m} className="mt-1 text-sm text-warning">{m}</p>)}
            </div>
          )}
        </Step>

        <DialogFooter>
          <Button variant="outline" onClick={onClose}>{t("common.cancel")}</Button>
          <Button onClick={() => g && apply(g)} disabled={!g || busy}>{t("syllabus.apply")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
