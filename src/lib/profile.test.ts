import { describe, expect, it } from "vitest";
import { isProfileEmpty, normalizeProfile, checkGroup } from "./profile";

describe("checkGroup", () => {
  const typed = { fullName: "А Б", group: "тс-01", groupId: null };
  const listed = { id: 990001, name: "ТС-01", faculty: "" };
  const deps = (available: boolean, found: typeof listed | null) => ({
    ensureGroups: async () => available,
    findGroup: async () => found,
  });

  it("takes the group from the list", async () => {
    expect(await checkGroup(typed, deps(true, listed))).toEqual({ profile: { ...typed, group: "ТС-01", groupId: 990001 }, unknown: false });
  });

  it("flags a group the list does not have", async () => {
    expect(await checkGroup(typed, deps(true, null))).toEqual({ profile: typed, unknown: true });
  });

  it("accepts any name when the list is unavailable or the group was already picked", async () => {
    expect(await checkGroup(typed, deps(false, null))).toEqual({ profile: typed, unknown: false });
    const picked = { ...typed, groupId: 990001 };
    expect(await checkGroup(picked, deps(true, null))).toEqual({ profile: picked, unknown: false });
  });
});

describe("profile helpers", () => {
  it("detects empty profile", () => {
    expect(isProfileEmpty({ fullName: "  ", group: "", groupId: null })).toBe(true);
    expect(isProfileEmpty({ fullName: "", group: "ТС-01", groupId: null })).toBe(false);
  });
  it("trims text fields", () => {
    expect(normalizeProfile({ fullName: " А Б ", group: " ТС-01 ", groupId: 990001 })).toEqual({
      fullName: "А Б", group: "ТС-01", groupId: 990001,
    });
  });
  it("drops the removed course field coming from an old profile", () => {
    const old = { fullName: "А Б", group: "ТС-01", groupId: 990001, course: 2 };
    expect(normalizeProfile(old)).toEqual({ fullName: "А Б", group: "ТС-01", groupId: 990001 });
  });
});
