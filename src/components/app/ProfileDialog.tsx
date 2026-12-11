import { useState } from "react";
import { toast } from "sonner";
import FormDialog from "@/components/app/FormDialog";
import { useChoice } from "@/components/app/ConfirmProvider";
import ProfileFields from "@/components/ProfileFields";
import { t } from "@/i18n/uk";
import { errorMessage } from "@/lib/api";
import { profileChanged, scheduleChanged } from "@/lib/events";
import { groupChangeDialog, groupDecision } from "@/lib/groupChange";
import { isProfileValid, normalizeProfile } from "@/lib/profile";
import { applyProfileChange, realDeps } from "@/lib/profileChange";
import { refreshExams } from "@/lib/examsSync";
import { reportImport } from "@/lib/scheduleSync";
import type { Profile } from "@/lib/types";

/** Edit ПІБ / група / курс. Changing the group reloads the schedule first (see applyProfileChange). */
export default function ProfileDialog({ profile, onClose }: { profile: Profile; onClose: () => void }) {
  const choose = useChoice();
  const [draft, setDraft] = useState<Profile>(profile);
  const [busy, setBusy] = useState(false);

  async function submit() {
    const next = normalizeProfile(draft);
    setBusy(true);
    try {
      // a new group: its schedule is downloaded first, then the user says what happens to the old subjects
      const r = await applyProfileChange(profile, next, {
        ...realDeps,
        decide: async (preview, group) => groupDecision(await choose(groupChangeDialog(preview, group)), preview),
      });
      if (r.cancelled) {
        setBusy(false);
        return;
      }
      profileChanged.emit();
      if (r.view) {
        scheduleChanged.emit();
        if (r.view.meta.groupId) void refreshExams(r.view.meta.groupId);
        if (r.view.import) reportImport(r.view.import, false);
        const group = r.view.meta.groupName ?? next.group;
        toast.success(t(r.removedOld ? "profile.changeGroupRemoved" : "profile.scheduleReloaded", { group }));
      } else {
        toast.success(t("common.saved"));
      }
      onClose();
    } catch (e) {
      toast.error(errorMessage(e));
      setBusy(false);
    }
  }

  return (
    <FormDialog
      title={t("profile.editTitle")}
      onClose={onClose} onSubmit={submit} busy={busy} canSubmit={isProfileValid(draft)}
    >
      <ProfileFields profile={draft} onChange={setDraft} autoFocus />
    </FormDialog>
  );
}
