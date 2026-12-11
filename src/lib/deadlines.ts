import { t } from "@/i18n/uk";
import { api } from "./api";
import { topicOf } from "./topic";
import type { Assignment, DeadlineItem, Kind } from "./types";

/** Manual deadlines flip `done`; a work is only closed («Зроблено»), see canToggleDeadline. */
export function toggleDeadline(item: DeadlineItem) {
  return item.source === "manual"
    ? api.setDeadlineDone(item.id, !item.done)
    : api.setAssignmentStatus(item.id, "done");
}

/** "Лабораторна №3" */
export function workHead(kind: Kind, number: number | null): string {
  return t(`assignments.kinds.${kind}`) + (number ? ` №${number}` : "");
}

/** Bold head + muted topic, rendered separately in rows. */
export function deadlineParts(d: DeadlineItem): { head: string; topic: string } {
  if (d.source === "manual" || !d.kind) return { head: d.title, topic: "" };
  return { head: workHead(d.kind, d.number), topic: topicOf(d.kind, d.number, d.title) };
}

export function assignmentParts(a: Assignment): { head: string; topic: string } {
  return { head: workHead(a.kind, a.number), topic: topicOf(a.kind, a.number, a.title) };
}

/** Single-line name for dialogs and tooltips. */
export function joinParts({ head, topic }: { head: string; topic: string }): string {
  return topic ? `${head} «${topic}»` : head;
}
