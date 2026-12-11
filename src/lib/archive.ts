// «Архів» on the «Предмети» page: archived subjects grouped by term, the newest term first.
import type { Subject, Term } from "./types";

export interface ArchiveGroup {
  /** null: the term is unknown (shown as «Без семестру»). */
  term: Term | null;
  subjects: Subject[];
}

export function groupArchive(archived: Subject[], terms: Term[]): ArchiveGroup[] {
  const byName = (a: Subject, b: Subject) => a.name.localeCompare(b.name, "uk");
  const groups: ArchiveGroup[] = terms
    .map((term) => ({ term, subjects: archived.filter((s) => s.archivedTerm === term.id).sort(byName) }))
    .filter((g) => g.subjects.length > 0);
  const known = new Set(terms.map((x) => x.id));
  const rest = archived.filter((s) => s.archivedTerm !== null && !known.has(s.archivedTerm)).sort(byName);
  return rest.length > 0 ? [...groups, { term: null, subjects: rest }] : groups;
}
