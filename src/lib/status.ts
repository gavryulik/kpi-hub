import { STATUSES, type DeadlineItem, type Status } from "./types";

/** Statuses only go forward (staying counts), so «Здано» is final. Rust enforces the same. */
export const canMoveTo = (from: Status, to: Status) => STATUSES.indexOf(to) >= STATUSES.indexOf(from);

/** A work checked off among the deadlines can not be unchecked. */
export const canToggleDeadline = (d: DeadlineItem) => d.source === "manual" || !d.done;

/** A finished work: its deadline is closed and it counts as completed. */
export const CLOSED: ReadonlySet<string> = new Set(["done", "submitted"]);
