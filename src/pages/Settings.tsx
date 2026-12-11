import { Archive, Bell, BookOpen, CalendarClock, CalendarRange, Database, EyeOff, FolderOpen, Lightbulb, Palette, Power, UserRound, type LucideIcon } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { toast } from "sonner";
import PageHeader from "@/components/app/PageHeader";
import BackupSection from "@/components/app/BackupSection";
import HiddenDisciplines from "@/components/app/HiddenDisciplines";
import ProfileDialog from "@/components/app/ProfileDialog";
import ThemeSwitch from "@/components/app/ThemeSwitch";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { Switch } from "@/components/ui/switch";
import { t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { formatOffset } from "@/lib/date";
import { profileChanged, scheduleChanged, semesterRequested, tourRequested } from "@/lib/events";
import { resetTour } from "@/lib/tour";
import { reportImport } from "@/lib/scheduleSync";
import { usePageTour } from "@/lib/usePageTour";
import type { NotificationSettings, Profile } from "@/lib/types";
import { cn } from "@/lib/utils";

const PRESET_OFFSETS = [10080, 1440, 180, 60, 30];
const LESSON_OFFSETS = [5, 10, 15, 30];

function Section({ icon: Icon, title, hint, tour, children }: { icon: LucideIcon; title: string; hint?: string; tour?: string; children: ReactNode }) {
  return (
    <section data-tour={tour} className="grid gap-6 border-b py-7 first:pt-0 last:border-b-0 md:grid-cols-[14rem_1fr]">
      <div>
        <h2 className="flex items-center gap-2 text-sm font-medium">
          <Icon className="size-4 text-muted-foreground" /> {title}
        </h2>
        {hint && <p className="mt-1.5 text-[13px] text-muted-foreground">{hint}</p>}
      </div>
      <div>{children}</div>
    </section>
  );
}

export default function Settings() {
  const [profile, setProfile] = useState<Profile>({ fullName: "", group: "", groupId: null });
  const [notif, setNotif] = useState<NotificationSettings>({ enabled: true, offsetsMin: [1440, 180], lessonsEnabled: true, lessonOffsetMin: 10 });
  const [dataDir, setDataDir] = useState<string | null>(null);
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [busy, setBusy] = useState(false);
  const [editingProfile, setEditingProfile] = useState(false);
  const [autoCreate, setAutoCreate] = useState(true);
  const [hasSchedule, setHasSchedule] = useState(false);
  const [importing, setImporting] = useState(false);
  usePageTour("settings", loaded);

  useEffect(() => {
    api.getDataDir().then(setDataDir).catch(() => setDataDir(null));
  }, []);

  useEffect(() => {
    Promise.all([api.getProfile(), api.getNotificationSettings()])
      .then(([p, n]) => { setProfile(p); setNotif(n); setLoaded(true); })
      .catch((e) => toast.error(errorMessage(e)));
    api.getAutostart().then(setAutostart).catch(() => setAutostart(null));
    api.getImportPrefs().then((p) => setAutoCreate(p.autoCreate)).catch(() => {});
    api.getSchedule().then((v) => setHasSchedule(v.lessons.some((l) => l.source === "kpi"))).catch(() => {});
    return profileChanged.on(() => {
      api.getProfile().then(setProfile).catch(() => {});
      api.getSchedule().then((v) => setHasSchedule(v.lessons.some((l) => l.source === "kpi"))).catch(() => {});
    });
  }, []);

  async function save() {
    setBusy(true);
    try {
      await api.setNotificationSettings(notif);
      toast.success(t("common.saved"));
    } catch (e) {
      toast.error(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  async function showTipsAgain() {
    try {
      await api.setTourState(resetTour());
      tourRequested.emit();
    } catch (e) {
      toast.error(errorMessage(e));
    }
  }

  async function changeAutostart(enabled: boolean) {
    setAutostart(enabled);
    try {
      await api.setAutostart(enabled);
    } catch {
      setAutostart(!enabled);
      toast.error(t("settings.autostartFailed"));
    }
  }

  async function changeAutoCreate(value: boolean) {
    setAutoCreate(value);
    try {
      await api.setImportPrefs({ autoCreate: value });
    } catch (e) {
      setAutoCreate(!value);
      toast.error(errorMessage(e));
    }
  }

  async function importNow() {
    setImporting(true);
    try {
      reportImport(await api.importSubjects(), true);
      scheduleChanged.emit();
    } catch (e) {
      toast.error(errorMessage(e));
    } finally {
      setImporting(false);
    }
  }

  const offsets = [...new Set([...PRESET_OFFSETS, ...notif.offsetsMin])].sort((a, b) => b - a);
  const toggleOffset = (m: number) =>
    setNotif((n) => ({
      ...n,
      offsetsMin: n.offsetsMin.includes(m) ? n.offsetsMin.filter((x) => x !== m) : [...n.offsetsMin, m],
    }));

  return (
    <div>
      <PageHeader tour="settings" title={t("nav.settings")} actions={<Button onClick={save} disabled={!loaded || busy}>{t("common.save")}</Button>} />

      {!loaded ? (
        <div className="space-y-3">
          <Skeleton className="h-9 w-full" />
          <Skeleton className="h-9 w-2/3" />
        </div>
      ) : (
        <div>
          <Section tour="settings-profile" icon={UserRound} title={t("settings.profile")} hint={t("settings.profileHint")}>
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="min-w-0 text-sm">
                <div className="truncate font-medium">{profile.fullName}</div>
                <div className="truncate text-muted-foreground">{profile.group}</div>
              </div>
              <Button variant="outline" onClick={() => setEditingProfile(true)}>{t("profile.edit")}</Button>
            </div>
          </Section>

          <Section tour="settings-theme" icon={Palette} title={t("settings.theme.title")} hint={t("settings.theme.hint")}>
            <ThemeSwitch />
          </Section>

          <Section tour="settings-notifications" icon={Bell} title={t("settings.notifications")} hint={t("settings.notificationsHint")}>
            <div className="flex items-center gap-2.5">
              <Switch id="notif-on" checked={notif.enabled} onCheckedChange={(v) => setNotif({ ...notif, enabled: v })} />
              <Label htmlFor="notif-on" className="font-normal">{t("settings.notificationsEnabled")}</Label>
            </div>
            <div className={cn("mt-5 transition-opacity", !notif.enabled && "pointer-events-none opacity-40")}>
              <div className="mb-2 text-[13px] text-muted-foreground">{t("settings.remindBefore")}</div>
              <div className="flex flex-wrap gap-2">
                {offsets.map((m) => {
                  const on = notif.offsetsMin.includes(m);
                  return (
                    <button
                      key={m} type="button" aria-pressed={on} onClick={() => toggleOffset(m)}
                      className={cn(
                        "h-8 rounded-full border px-3.5 text-[13px] tabular-nums outline-none transition-colors focus-visible:ring-2 focus-visible:ring-ring",
                        on ? "border-primary/40 bg-primary/10 font-medium text-brand" : "text-muted-foreground hover:text-foreground",
                      )}
                    >
                      {formatOffset(m)}
                    </button>
                  );
                })}
              </div>
            </div>
          </Section>

          <Section icon={CalendarClock} title={t("settings.lessons")} hint={t("settings.lessonsHint")}>
            <div className="flex items-center gap-2.5">
              <Switch
                id="lessons-on" checked={notif.lessonsEnabled}
                onCheckedChange={(v) => setNotif({ ...notif, lessonsEnabled: v })}
              />
              <Label htmlFor="lessons-on" className="font-normal">{t("settings.lessonsEnabled")}</Label>
            </div>
            <div className={cn("mt-5 transition-opacity", !notif.lessonsEnabled && "pointer-events-none opacity-40")}>
              <div className="mb-2 text-[13px] text-muted-foreground">{t("settings.lessonRemindBefore")}</div>
              <div className="flex flex-wrap gap-2" role="radiogroup" aria-label={t("settings.lessonRemindBefore")}>
                {[...new Set([...LESSON_OFFSETS, notif.lessonOffsetMin])].sort((a, b) => a - b).map((m) => {
                  const on = notif.lessonOffsetMin === m;
                  return (
                    <button
                      key={m} type="button" role="radio" aria-checked={on}
                      onClick={() => setNotif({ ...notif, lessonOffsetMin: m })}
                      className={cn(
                        "h-8 rounded-full border px-3.5 text-[13px] tabular-nums outline-none transition-colors focus-visible:ring-2 focus-visible:ring-ring",
                        on ? "border-primary/40 bg-primary/10 font-medium text-brand" : "text-muted-foreground hover:text-foreground",
                      )}
                    >
                      {formatOffset(m)}
                    </button>
                  );
                })}
              </div>
            </div>
          </Section>

          <Section tour="settings-subjects" icon={BookOpen} title={t("settings.subjectsFromSchedule")} hint={t("settings.subjectsFromScheduleHint")}>
            <div className="flex items-center gap-2.5">
              <Switch id="auto-subjects" checked={autoCreate} onCheckedChange={changeAutoCreate} />
              <Label htmlFor="auto-subjects" className="font-normal">{t("settings.autoCreateSubjects")}</Label>
            </div>
            <div className="mt-4 flex items-center gap-3">
              <Button variant="outline" onClick={importNow} disabled={importing || !hasSchedule}>
                {t("settings.importSubjects")}
              </Button>
              {!hasSchedule && <span className="text-xs text-muted-foreground">{t("settings.noScheduleToImport")}</span>}
            </div>
          </Section>

          <Section icon={CalendarRange} title={t("semester.settingsTitle")} hint={t("semester.settingsHint")}>
            <div>
              <Button variant="outline" onClick={() => semesterRequested.emit()}>{t("semester.start")}</Button>
            </div>
          </Section>

          <Section icon={EyeOff} title={t("electives.settingsTitle")} hint={t("electives.settingsHint")}>
            <HiddenDisciplines />
          </Section>

          <Section tour="settings-data" icon={Database} title={t("settings.data")} hint={t("settings.dataHint")}>
            <div className="flex flex-wrap items-center gap-3">
              <div className="min-w-0 flex-1">
                <div className="text-[13px] font-medium">{t("settings.dataFolder")}</div>
                <div className="truncate text-xs text-muted-foreground" title={dataDir ?? undefined}>{dataDir ?? "…"}</div>
              </div>
              <Button
                variant="outline" size="sm"
                onClick={() => api.revealDataDir().catch((e) => toast.error(errorMessage(e)))}
              >
                <FolderOpen /> {t("settings.revealDataFolder")}
              </Button>
            </div>
          </Section>

          <Section tour="settings-backup" icon={Archive} title={t("backup.title")} hint={t("backup.hint")}>
            <BackupSection />
          </Section>

          <Section icon={Power} title={t("settings.background")} hint={t("settings.autostartHint")}>
            <div className="flex items-center gap-2.5">
              <Switch
                id="autostart" disabled={autostart === null}
                checked={autostart ?? false} onCheckedChange={changeAutostart}
              />
              <Label htmlFor="autostart" className="font-normal">{t("settings.autostart")}</Label>
            </div>
          </Section>

          <Section icon={Lightbulb} title={t("tour.settingsTitle")} hint={t("tour.settingsHint")}>
            <Button variant="outline" onClick={showTipsAgain}>{t("tour.showAgain")}</Button>
          </Section>
        </div>
      )}
      {editingProfile && <ProfileDialog profile={profile} onClose={() => setEditingProfile(false)} />}
    </div>
  );
}
