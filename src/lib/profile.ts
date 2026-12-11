import type { KpiGroup, Profile } from "./types";

export function normalizeProfile(p: Profile): Profile {
  return { fullName: p.fullName.trim(), group: p.group.trim(), groupId: p.groupId ?? null };
}

/** A profile counts as empty (→ show onboarding) when nothing has been filled in. */
export function isProfileEmpty(p: Profile): boolean {
  return p.fullName.trim() === "" && p.group.trim() === "";
}

const norm = (s: string) => s.trim().toLowerCase().replace(/\s+/g, "");

/** True when `next` points to another group than `old` (ids if both known, else names). */
export function isGroupChanged(old: Profile, next: Profile): boolean {
  if (old.groupId !== null && next.groupId !== null) return old.groupId !== next.groupId;
  return norm(old.group) !== norm(next.group);
}

/** Same rules as the first-run screen: ПІБ and group are required. */
export function isProfileValid(p: Profile): boolean {
  return p.fullName.trim() !== "" && p.group.trim() !== "";
}

/**
 * First run: matches the typed group with the KPI list. `unknown` means the list is there and does
 * not have it; without the list any name is accepted.
 */
export async function checkGroup(
  profile: Profile,
  deps: { ensureGroups(): Promise<boolean>; findGroup(name: string): Promise<KpiGroup | null> },
): Promise<{ profile: Profile; unknown: boolean }> {
  if (profile.groupId || !(await deps.ensureGroups())) return { profile, unknown: false };
  const g = await deps.findGroup(profile.group);
  return g ? { profile: { ...profile, group: g.name, groupId: g.id }, unknown: false } : { profile, unknown: true };
}
