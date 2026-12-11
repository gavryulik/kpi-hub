import { describe, expect, it } from "vitest";
import { canMoveTo, canToggleDeadline } from "./status";
import { STATUSES } from "./types";
import type { DeadlineItem } from "./types";

describe("statuses only go forward", () => {
  const open = (from: (typeof STATUSES)[number]) => STATUSES.filter((to) => canMoveTo(from, to));
  it("a step or a jump ahead, never back", () => {
    expect(open("todo")).toEqual(["todo", "in_progress", "done", "submitted"]);
    expect(open("in_progress")).toEqual(["in_progress", "done", "submitted"]);
    expect(open("done")).toEqual(["done", "submitted"]);
  });
  it("«Здано» is final", () => {
    expect(open("submitted")).toEqual(["submitted"]);
  });
  it("a closed work can not be unchecked among deadlines, a manual deadline can", () => {
    const item = (source: DeadlineItem["source"], done: boolean) => ({ source, done }) as DeadlineItem;
    expect(canToggleDeadline(item("assignment", false))).toBe(true);
    expect(canToggleDeadline(item("assignment", true))).toBe(false);
    expect(canToggleDeadline(item("manual", true))).toBe(true);
  });
});
