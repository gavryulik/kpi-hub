import { useEffect, useState } from "react";
import { toast } from "sonner";
import { formatCount, t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { scheduleChanged, semesterRequested } from "@/lib/events";
import { shouldStartMain } from "@/lib/tour";
import { tourIsActive } from "@/lib/tourRunner";
import type { SemesterProposal, SemesterStart } from "@/lib/types";
import SemesterDialog from "./SemesterDialog";

const WAIT_MS = 1500;

/**
 * Owns the «Новий семестр» window. By itself: after a refresh noticed the next semester and the
 * session is over; never on top of the tour or of «Позначте свої». By hand: from «Налаштування».
 */
export default function SemesterHost() {
  const [open, setOpen] = useState<SemesterProposal | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const auto = async () => {
      clearTimeout(timer);
      if (tourIsActive() || shouldStartMain(await api.getTourState()) || (await api.getElectives()).ask) {
        timer = setTimeout(() => void auto().catch(warn), WAIT_MS);
        return;
      }
      const p = await api.semesterProposal(true);
      if (!live || !p) return;
      // BUG-21: the refresh that brought the semester leaves «Розклад оновлено» in the corner,
      // right over the window's «Перенести в архів»; the window says more than the toast
      toast.dismiss();
      setOpen((o) => o ?? p);
    };
    const manual = async () => {
      const p = await api.semesterProposal(false);
      if (live && p) setOpen(p);
    };
    const warn = (e: unknown) => console.warn("semester:", e);
    void auto().catch(warn);
    const off = [
      scheduleChanged.on(() => void auto().catch(warn)),
      semesterRequested.on(() => void manual().catch((e) => toast.error(errorMessage(e)))),
    ];
    return () => { live = false; clearTimeout(timer); off.forEach((f) => f()); };
  }, []);

  if (!open) return null;

  async function start(input: SemesterStart) {
    setBusy(true);
    try {
      const done = await api.startSemester(input);
      setOpen(null);
      const term = done.term ? t("semester.started", { term: done.term.label }) : undefined;
      if (done.archived + done.fresh > 0) toast.success(t("semester.archived", { count: formatCount(done.archived, "subjectsCount") }), { description: term });
      else if (term) toast.success(term);
      scheduleChanged.emit();
    } catch (e) {
      toast.error(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  // the automatic window: «Не зараз» and closing it forget this change (the manual one stays)
  async function later() {
    const auto = open?.auto;
    setOpen(null);
    if (auto) await api.declineSemester().catch((e) => toast.error(errorMessage(e)));
  }

  return <SemesterDialog proposal={open} busy={busy} onStart={start} onLater={later} onClose={later} />;
}
