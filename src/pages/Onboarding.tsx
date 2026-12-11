import { motion } from "motion/react";
import appIcon from "@/assets/app-icon.svg";
import { useState } from "react";
import { toast } from "sonner";
import { useConfirm } from "@/components/app/ConfirmProvider";
import ProfileFields from "@/components/ProfileFields";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { checkGroup, normalizeProfile } from "@/lib/profile";
import { ensureGroups } from "@/lib/scheduleSync";
import { profileChanged } from "@/lib/events";
import { afterOnboarding } from "@/lib/tour";
import type { Profile } from "@/lib/types";

export default function Onboarding({ onDone }: { onDone: () => void }) {
  const [profile, setProfile] = useState<Profile>({ fullName: "", group: "", groupId: null });
  const [busy, setBusy] = useState(false);
  const confirm = useConfirm();

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      const checked = await checkGroup(normalizeProfile(profile), { ensureGroups: () => ensureGroups(), findGroup: api.findGroup });
      if (checked.unknown) {
        const ok = await confirm({
          title: t("onboarding.unknownGroupTitle"),
          description: t("onboarding.unknownGroupText", { group: checked.profile.group }),
          confirmLabel: t("common.continue"),
        });
        if (!ok) {
          setBusy(false);
          return;
        }
      }
      await api.setProfile(checked.profile);
      // The main tour starts once, right after the first run; a failure here must not block the start.
      await api.setTourState(afterOnboarding()).catch((e) => console.error("tour state not saved", e));
      profileChanged.emit();
      onDone();
    } catch (err) {
      toast.error(errorMessage(err));
      setBusy(false);
    }
  }

  return (
    <div className="grid h-screen place-items-center bg-sidebar p-6">
      <motion.form
        onSubmit={submit}
        initial={{ opacity: 0, y: 12, scale: 0.98 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        transition={{ duration: 0.35, ease: [0.22, 1, 0.36, 1] }}
        className="w-full max-w-md rounded-2xl border bg-card p-8 shadow-elevated"
      >
        <img src={appIcon} alt="" className="mb-6 size-12 rounded-[11px] dark:ring-1 dark:ring-border" draggable={false} />
        <h1 className="text-2xl font-semibold tracking-tight">{t("onboarding.title")}</h1>
        <p className="mt-2 text-sm text-muted-foreground">{t("onboarding.subtitle")}</p>
        <div className="mt-7">
          <ProfileFields profile={profile} onChange={setProfile} autoFocus />
        </div>
        <Button type="submit" size="lg" className="mt-7 w-full" disabled={busy || !profile.fullName.trim() || !profile.group.trim()}>
          {t("onboarding.start")}
        </Button>
      </motion.form>
    </div>
  );
}
