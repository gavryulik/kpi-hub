import FormField from "@/components/app/FormField";
import GroupCombobox from "@/components/app/GroupCombobox";
import { Input } from "@/components/ui/input";
import { t } from "@/i18n/uk";
import type { Profile } from "@/lib/types";

/** ПІБ and group — shared by Settings and the first-run onboarding. */
export default function ProfileFields({
  profile, onChange, autoFocus,
}: { profile: Profile; onChange: (p: Profile) => void; autoFocus?: boolean }) {
  return (
    <div className="grid gap-4">
      <FormField label={t("settings.fullName")} htmlFor="pf-name">
        <Input
          id="pf-name" autoFocus={autoFocus} value={profile.fullName}
          onChange={(e) => onChange({ ...profile, fullName: e.target.value })}
        />
      </FormField>
      <FormField label={t("settings.group")} htmlFor="pf-group">
        <GroupCombobox
          id="pf-group" value={profile.group} groupId={profile.groupId}
          onChange={(group, groupId) => onChange({ ...profile, group, groupId })}
        />
      </FormField>
    </div>
  );
}
