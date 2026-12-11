import { useEffect, useState } from "react";
import { toast } from "sonner";
import { api, errorMessage } from "@/lib/api";
import { electivesRequested, scheduleChanged } from "@/lib/events";
import { reportImport } from "@/lib/scheduleSync";
import { shouldStartMain } from "@/lib/tour";
import { tourIsActive } from "@/lib/tourRunner";
import type { Elective } from "@/lib/types";
import ElectivesDialog from "./ElectivesDialog";

const TOUR_POLL_MS = 1500;

type Open = { mode: "pending" | "all"; list: Elective[] };

/** Owns the window of overlapping disciplines; opens it by itself once for a new group's schedule. */
export default function ElectivesHost() {
  const [open, setOpen] = useState<Open | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const show = async (mode: "pending" | "all") => {
      const v = await api.getElectives();
      const list = mode === "all" ? v.all : v.pending;
      if (live && list.length > 0) setOpen({ mode, list });
    };
    // by itself: never on top of the tour that starts after onboarding
    const auto = async () => {
      clearTimeout(timer);
      const v = await api.getElectives();
      if (!live || !v.ask) return;
      if (tourIsActive() || shouldStartMain(await api.getTourState())) {
        timer = setTimeout(() => void auto().catch(warn), TOUR_POLL_MS);
        return;
      }
      setOpen((o) => o ?? { mode: "pending", list: v.pending });
    };
    const warn = (e: unknown) => console.warn("electives:", e);
    void auto().catch(warn);
    const off = [
      scheduleChanged.on(() => void auto().catch(warn)),
      electivesRequested.on((mode) => void show(mode).catch((e) => toast.error(errorMessage(e)))),
    ];
    return () => { live = false; clearTimeout(timer); off.forEach((f) => f()); };
  }, []);

  if (!open) return null;

  async function finish(job: () => Promise<void>) {
    setBusy(true);
    try {
      await job();
      setOpen(null);
      scheduleChanged.emit();
    } catch (e) {
      toast.error(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  const decide = (shown: string[], hidden: string[]) =>
    finish(async () => {
      const report = await api.decideElectives(shown, hidden);
      if (report) reportImport(report, false);
    });
  // choosing again: «Пропустити» and closing leave the earlier decisions as they are
  const again = open.mode === "all";

  return (
    <ElectivesDialog
      list={open.list}
      busy={busy}
      onSave={decide}
      onSkip={() => (again ? setOpen(null) : void decide(open.list.map((e) => e.name), []))}
      onClose={() => (again ? setOpen(null) : void finish(() => api.dismissElectives()))}
    />
  );
}
