import { t } from "@/i18n/uk";
import { api } from "./api";
import { fetchCurrentWeek, fetchLessonsRaw, ScheduleError } from "./kpiApi";
import { isGroupChanged, isProfileValid, normalizeProfile } from "./profile";
import { ensureGroups, exclusiveSchedule } from "./scheduleSync";
import type { GroupDecision } from "./groupChange";
import type { GroupChangePreview, KpiGroup, Profile, ScheduleView } from "./types";

export class ProfileError extends Error {}

export interface ProfileDeps {
  ensureGroups(): Promise<boolean>;
  findGroup(name: string): Promise<KpiGroup | null>;
  fetchLessons(groupId: number): Promise<{ raw: string; pairs: number }>;
  fetchWeek(): Promise<1 | 2 | null>;
  /** What the new schedule would leave without a subject's counterpart. */
  preview(raw: string): Promise<GroupChangePreview>;
  /** Asks the user: delete the old subjects, keep them, or cancel. */
  decide(preview: GroupChangePreview, groupName: string): Promise<GroupDecision>;
  /** Replaces the schedule, resets the old group's decisions, saves the profile (one transaction in Rust). */
  changeGroup(change: { groupId: number; groupName: string; raw: string; currentWeek: number | null; removeOld: boolean; profile: Profile }): Promise<ScheduleView>;
  setProfile(p: Profile): Promise<void>;
  /** Serialises with background refreshes. */
  exclusive(job: () => Promise<ScheduleView | null>): Promise<ScheduleView | null>;
}

export const realDeps: Omit<ProfileDeps, "decide"> = {
  ensureGroups: () => ensureGroups(),
  findGroup: (n) => api.findGroup(n),
  fetchLessons: fetchLessonsRaw,
  fetchWeek: fetchCurrentWeek,
  preview: (raw) => api.groupChangePreview(raw),
  changeGroup: (change) => api.changeGroup(change),
  setProfile: (p) => api.setProfile(p),
  exclusive: exclusiveSchedule,
};

export interface ProfileChangeResult {
  groupChanged: boolean;
  /** The user cancelled in the group change dialog: nothing was saved. */
  cancelled?: boolean;
  /** Old subjects were deleted. */
  removedOld?: boolean;
  /** The new group's schedule, when the group changed. */
  view: ScheduleView | null;
}

/**
 * Saves an edited profile. A new group is saved only after its schedule was downloaded and the user
 * confirmed what happens to the old subjects: if anything fails or is cancelled, the profile (and
 * the old schedule) stay as they were.
 */
export async function applyProfileChange(old: Profile, next: Profile, deps: ProfileDeps): Promise<ProfileChangeResult> {
  const p = normalizeProfile(next);
  if (!isProfileValid(p)) throw new ProfileError(t("profile.errors.required"));

  if (!isGroupChanged(old, p)) {
    // Keep the stored group as is (the typed text may differ from it in case or spacing only).
    await deps.setProfile({ ...p, group: old.group, groupId: old.groupId ?? p.groupId });
    return { groupChanged: false, view: null };
  }

  let group: KpiGroup | null = p.groupId ? { id: p.groupId, name: p.group, faculty: "" } : null;
  if (!group) {
    if (!(await deps.ensureGroups())) throw new ScheduleError(t("profile.errors.groupsUnavailable"));
    group = await deps.findGroup(p.group);
    if (!group) throw new ScheduleError(t("schedule.errors.groupNotFound", { name: p.group }));
  }
  const target = group;

  const asked: { decision: GroupDecision } = { decision: "cancel" };
  const view = await deps.exclusive(async () => {
    const [{ raw }, week] = await Promise.all([deps.fetchLessons(target.id), deps.fetchWeek()]);
    const preview = await deps.preview(raw);
    const decision = await deps.decide(preview, target.name);
    asked.decision = decision;
    if (decision === "cancel") return null;
    return deps.changeGroup({
      groupId: target.id, groupName: target.name, raw, currentWeek: week,
      removeOld: decision === "remove", profile: { ...p, group: target.name, groupId: target.id },
    });
  });
  if (!view) return { groupChanged: false, cancelled: true, view: null };
  return { groupChanged: true, removedOld: asked.decision === "remove", view };
}
