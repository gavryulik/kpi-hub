import { describe, expect, it, vi } from "vitest";
import { ScheduleError } from "./kpiApi";
import { applyProfileChange, ProfileError, type ProfileDeps } from "./profileChange";
import type { GroupDecision } from "./groupChange";
import type { GroupChangePreview, KpiGroup, Profile, ScheduleView } from "./types";

const old: Profile = { fullName: "Іваненко Іван", group: "ТС-01", groupId: 990001 };
const view = {} as ScheduleView;
const newGroup: KpiGroup = { id: 7000, name: "ЯЯ-11", faculty: "" };
const preview: GroupChangePreview = { subjects: 2, works: 5, materials: 1, names: ["Хімія", "Фізика"], kept: 1, manual: 0 };

function deps(over: Partial<ProfileDeps> = {}) {
  const d = {
    ensureGroups: vi.fn(async () => true),
    findGroup: vi.fn(async () => newGroup as KpiGroup | null),
    fetchLessons: vi.fn(async () => ({ raw: "{}", pairs: 3 })),
    fetchWeek: vi.fn(async () => 1 as const),
    preview: vi.fn(async () => preview),
    decide: vi.fn(async () => "remove" as GroupDecision),
    changeGroup: vi.fn(async () => view),
    setProfile: vi.fn(async () => {}),
    exclusive: vi.fn((job: () => Promise<ScheduleView | null>) => job()),
    ...over,
  };
  return d satisfies ProfileDeps;
}

describe("applyProfileChange", () => {
  it("only the name changed: saves the profile and touches nothing else", async () => {
    const d = deps();
    const r = await applyProfileChange(old, { ...old, fullName: "  Петренко Петро " }, d);
    expect(r).toEqual({ groupChanged: false, view: null });
    expect(d.setProfile).toHaveBeenCalledWith({ ...old, fullName: "Петренко Петро" });
    expect(d.fetchLessons).not.toHaveBeenCalled();
    expect(d.changeGroup).not.toHaveBeenCalled();
    expect(d.exclusive).not.toHaveBeenCalled();
  });

  it("the same group typed differently counts as unchanged", async () => {
    const d = deps();
    const r = await applyProfileChange(old, { ...old, group: "тс-01", groupId: null }, d);
    expect(r.groupChanged).toBe(false);
    expect(d.setProfile).toHaveBeenCalledWith(old);
  });

  it("new group: downloads the schedule, asks about the old subjects, then changes all in one call", async () => {
    const d = deps();
    const r = await applyProfileChange(old, { ...old, group: "ЯЯ-11", groupId: 7000 }, d);
    expect(r).toEqual({ groupChanged: true, removedOld: true, view });
    expect(d.preview).toHaveBeenCalledWith("{}");
    expect(d.decide).toHaveBeenCalledWith(preview, "ЯЯ-11");
    expect(d.changeGroup).toHaveBeenCalledWith({
      groupId: 7000, groupName: "ЯЯ-11", raw: "{}", currentWeek: 1, removeOld: true,
      profile: { ...old, group: "ЯЯ-11", groupId: 7000 },
    });
    expect(d.setProfile).not.toHaveBeenCalled(); // the profile is saved with the group, in Rust
  });

  it("«залишити старі предмети» changes the group without deleting", async () => {
    const d = deps({ decide: vi.fn(async () => "keep" as GroupDecision) });
    const r = await applyProfileChange(old, { ...old, group: "ЯЯ-11", groupId: 7000 }, d);
    expect(r).toEqual({ groupChanged: true, removedOld: false, view });
    expect(vi.mocked(d.changeGroup).mock.calls[0][0].removeOld).toBe(false);
  });

  it("cancelled in the dialog: nothing is changed or saved", async () => {
    const d = deps({ decide: vi.fn(async () => "cancel" as GroupDecision) });
    const r = await applyProfileChange(old, { ...old, group: "ЯЯ-11", groupId: 7000 }, d);
    expect(r).toEqual({ groupChanged: false, cancelled: true, view: null });
    expect(d.changeGroup).not.toHaveBeenCalled();
    expect(d.setProfile).not.toHaveBeenCalled();
  });

  it("a typed group is looked up in the KPI list", async () => {
    const d = deps();
    await applyProfileChange(old, { ...old, group: "кв11", groupId: null }, d);
    expect(d.findGroup).toHaveBeenCalledWith("кв11");
    expect(vi.mocked(d.changeGroup).mock.calls[0][0].profile).toEqual({ ...old, group: "ЯЯ-11", groupId: 7000 });
  });

  it("download failed: the profile and the schedule stay as they were", async () => {
    const d = deps({ fetchLessons: vi.fn(async () => { throw new ScheduleError("offline"); }) });
    await expect(applyProfileChange(old, { ...old, group: "ЯЯ-11", groupId: 7000 }, d)).rejects.toThrow("offline");
    expect(d.decide).not.toHaveBeenCalled();
    expect(d.changeGroup).not.toHaveBeenCalled();
    expect(d.setProfile).not.toHaveBeenCalled();
  });

  it("unknown group: error, nothing is downloaded or saved", async () => {
    const d = deps({ findGroup: vi.fn(async () => null) });
    await expect(applyProfileChange(old, { ...old, group: "Нема", groupId: null }, d)).rejects.toThrow(ScheduleError);
    expect(d.fetchLessons).not.toHaveBeenCalled();
    expect(d.setProfile).not.toHaveBeenCalled();
  });

  it("empty ПІБ or group is rejected before anything happens", async () => {
    const d = deps();
    await expect(applyProfileChange(old, { ...old, fullName: "   " }, d)).rejects.toThrow(ProfileError);
    await expect(applyProfileChange(old, { ...old, group: "", groupId: null }, d)).rejects.toThrow(ProfileError);
    expect(d.setProfile).not.toHaveBeenCalled();
    expect(d.fetchLessons).not.toHaveBeenCalled();
  });
});
