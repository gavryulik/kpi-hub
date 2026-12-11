// The «Новий семестр» window: what is ticked and what is sent.
import { formatCount, t } from "@/i18n/uk";
import type { SemesterProposal, SemesterRow, SemesterStart, Term } from "./types";

export const termKey = (term: Pick<Term, "year" | "half">) => `${term.year}-${term.half}`;

/** Ticked when the window opens: the subjects that are not in the new schedule. */
export const initialArchive = (p: SemesterProposal): number[] => p.gone.map((r) => r.id);

/** Under a subject's name: what goes to the archive with it. */
export function rowDetails(r: SemesterRow): string {
  const parts = [r.works > 0 ? formatCount(r.works, "works") : t("semester.noWorks")];
  if (r.hasRso) parts.push(t("semester.withRso"));
  return parts.join(" · ");
}

/** A continuing subject can start afresh unless it is yearly or in a combined grading. */
export const canStartAfresh = (r: SemesterRow) => !r.yearly && !r.combined;

/** «Почати з чистого аркуша» chosen for a continuing subject; `copyRso` is «Скопіювати РСО». */
export type FreshChoice = Record<number, { copyRso: boolean }>;

/** The default of «Скопіювати РСО»: on, when there are rules to copy. */
export const freshDefault = (r: SemesterRow) => ({ copyRso: r.hasRso });

export function startInput(p: SemesterProposal, closingKey: string, archive: number[], fresh: FreshChoice = {}): SemesterStart {
  const closing = p.options.find((o) => termKey(o) === closingKey) ?? p.closing;
  // only subjects of the window, each once, in the order of the window
  const rows = [...p.gone, ...p.continuing, ...p.other];
  const ids = rows.map((r) => r.id).filter((id, i, all) => archive.includes(id) && all.indexOf(id) === i);
  const afresh = p.continuing
    .filter((r) => canStartAfresh(r) && fresh[r.id])
    .map((r) => ({ subjectId: r.id, copyRso: r.hasRso && fresh[r.id].copyRso }));
  return { closing: { year: closing.year, half: closing.half }, archive: ids, fresh: afresh };
}
