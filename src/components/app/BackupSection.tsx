import { listen } from "@tauri-apps/api/event";
import { Archive, ArchiveRestore } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { toast } from "sonner";
import { useConfirm } from "@/components/app/ConfirmProvider";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { backupStale, restoreWarning } from "@/lib/backup";
import { formatDate } from "@/lib/date";
import { formatBytes } from "@/lib/materials";
import type { BackupStatus } from "@/lib/types";

/** «Резервна копія»: make a zip of the data, or bring the data back from one. */
export default function BackupSection() {
  const confirm = useConfirm();
  const [status, setStatus] = useState<BackupStatus | null>(null);
  const [busy, setBusy] = useState<"backup" | "restore" | null>(null);
  const [percent, setPercent] = useState(0);

  const load = useCallback(() => { api.backupStatus().then(setStatus).catch(() => setStatus(null)); }, []);
  useEffect(load, [load]);
  useEffect(() => {
    const off = listen<{ done: number; total: number }>("backup-progress", ({ payload }) =>
      setPercent(payload.total > 0 ? Math.min(100, Math.round((payload.done / payload.total) * 100)) : 0));
    return () => { off.then((f) => f()); };
  }, []);

  async function make() {
    setPercent(0);
    setBusy("backup");
    try {
      const path = await api.createBackup();
      if (path) toast.success(t("backup.saved", { path }));
      load();
    } catch (e) {
      toast.error(errorMessage(e));
    } finally {
      setBusy(null);
    }
  }

  async function restore() {
    setPercent(0);
    setBusy("restore");
    try {
      const info = await api.pickRestore();
      if (info) {
        const ok = await confirm({
          title: t("backup.confirmTitle"), description: restoreWarning(info),
          confirmLabel: t("backup.replace"), destructive: true,
        });
        // the app restarts by itself, so the buttons stay disabled
        if (ok) return await api.applyRestore();
        await api.cancelRestore();
      }
      setBusy(null);
    } catch (e) {
      toast.error(errorMessage(e));
      setBusy(null);
    }
  }

  const stale = status && backupStale(status.lastBackupAt, Date.now());
  return (
    <div className="grid gap-3">
      <div className="text-sm">
        {status?.lastBackupAt ? t("backup.last", { date: formatDate(status.lastBackupAt) }) : t("backup.never")}
        {status && <span className="text-muted-foreground"> · {t("backup.size", { size: formatBytes(status.size) })}</span>}
      </div>
      {stale && <p className="-mt-1 text-[13px] text-warning">{t("backup.remind")}</p>}
      <div className="flex flex-wrap gap-2">
        <Button variant="outline" onClick={make} disabled={!!busy}><Archive /> {t("backup.make")}</Button>
        <Button variant="outline" onClick={restore} disabled={!!busy}><ArchiveRestore /> {t("backup.restore")}</Button>
      </div>
      {busy && (
        <div className="grid gap-1.5" role="status">
          <div className="h-1 overflow-hidden rounded-full bg-muted">
            <div className="h-full bg-primary transition-[width] duration-200" style={{ width: `${percent}%` }} />
          </div>
          <span className="text-xs text-muted-foreground">
            {busy === "backup" ? t("backup.working", { percent }) : t("backup.checking")}
          </span>
        </div>
      )}
    </div>
  );
}
