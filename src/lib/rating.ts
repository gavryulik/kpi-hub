import { formatNumber } from "@/i18n/uk";
import type { RsoBrief, SubjectStats } from "./types";

export interface RatingRow<S> {
  /** The subject the row stands for and opens; part 1 of a combined grading. */
  subject: S;
  title: string;
  /** «70 + 30» for a combined grading. */
  parts: string | null;
  rso: RsoBrief | null;
  works: { done: number; total: number } | null;
}

/** One row per rating: a combined pair appears once, at the place of its part 1. */
export function ratingRows<S extends { id: number; name: string }>(
  subjects: S[],
  stats: Record<number, SubjectStats>,
): RatingRow<S>[] {
  return subjects.flatMap((subject) => {
    const st = stats[subject.id];
    const group = st?.group;
    if (group && group.firstSubjectId !== subject.id) return [];
    return [{
      subject,
      title: group ? group.name : subject.name,
      parts: group ? group.parts.map(formatNumber).join(" + ") : null,
      rso: st?.rso ?? null,
      works: group ? group.works : (st?.works ?? null),
    }];
  });
}
