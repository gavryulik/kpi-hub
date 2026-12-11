/** «Скільки балів отримано?» — when to ask, and out of how many. */
import type { GradingSummary, Status } from "./types";

export const becameSubmitted = (before: Status | null, after: Status) => after === "submitted" && before !== "submitted";

/** The element the work counts for; null = nothing to score against. */
export function scoreTarget(summary: GradingSummary | null, assignmentId: number): { itemName: string; max: number } | null {
  const item = summary?.items.find((i) => i.slots.some((s) => s.assignmentId === assignmentId && !s.extra));
  return item ? { itemName: item.name, max: item.maxPoints } : null;
}
