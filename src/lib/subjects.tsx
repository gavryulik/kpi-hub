import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { toast } from "sonner";
import { api, errorMessage } from "./api";
import { gradingChanged, scheduleChanged } from "./events";
import type { Subject, SubjectStats, Term } from "./types";

interface SubjectsCtx {
  /** Active subjects: everything except «Архів». */
  subjects: Subject[];
  /** Subjects in «Архів» (opened from «Предмети» and search only). */
  archived: Subject[];
  /** Terms that have archived subjects, the newest first. */
  terms: Term[];
  /** Open (todo / in progress) assignments per subject id. */
  openCounts: Record<number, number>;
  /** Works progress and РСО numbers per subject id. */
  stats: Record<number, SubjectStats>;
  /** Call after any subject or assignment change. */
  reload: () => void;
  byId: (id: number | null) => Subject | undefined;
}

const Ctx = createContext<SubjectsCtx>({ subjects: [], archived: [], terms: [], openCounts: {}, stats: {}, reload: () => {}, byId: () => undefined });
export const useSubjects = () => useContext(Ctx);

export function SubjectsProvider({ children }: { children: ReactNode }) {
  const [all, setAll] = useState<Subject[]>([]);
  const [terms, setTerms] = useState<Term[]>([]);
  const [openCounts, setOpenCounts] = useState<Record<number, number>>({});
  const [stats, setStats] = useState<Record<number, SubjectStats>>({});
  const [tick, setTick] = useState(0);

  // The schedule import creates subjects behind the UI's back, so refresh when it reports a change.
  useEffect(() => scheduleChanged.on(() => setTick((x) => x + 1)), []);
  // Scores and grading rules change the numbers on subject cards and in the rating.
  useEffect(() => gradingChanged.on(() => setTick((x) => x + 1)), []);

  useEffect(() => {
    Promise.all([api.listSubjects(), api.listAssignments(null), api.listSubjectStats(), api.archiveTerms()])
      .then(([subs, works, st, archiveTerms]) => {
        setTerms(archiveTerms);
        const counts: Record<number, number> = {};
        for (const a of works) {
          if (a.status === "todo" || a.status === "in_progress") counts[a.subjectId] = (counts[a.subjectId] ?? 0) + 1;
        }
        setAll(subs);
        setOpenCounts(counts);
        setStats(Object.fromEntries(st.map((x) => [x.subjectId, x])));
      })
      .catch((e) => toast.error(errorMessage(e)));
  }, [tick]);

  const subjects = useMemo(() => all.filter((s) => s.archivedTerm === null), [all]);
  const archived = useMemo(() => all.filter((s) => s.archivedTerm !== null), [all]);
  const reload = useCallback(() => setTick((x) => x + 1), []);
  // any subject, archived too: a work or a search hit can point at one
  const byId = useCallback((id: number | null) => all.find((s) => s.id === id), [all]);
  return <Ctx.Provider value={{ subjects, archived, terms, openCounts, stats, reload, byId }}>{children}</Ctx.Provider>;
}

/**
 * Up to 4 letters for the colored subject tile: short name, else word initials. Four, not three:
 * the suggested short names («Філо», «ОПІС») must look the same here as in the menu (BUG-22).
 */
export function subjectInitials(s: Pick<Subject, "name" | "shortName">): string {
  if (s.shortName) return [...s.shortName.trim()].slice(0, 4).join("");
  const letters = s.name.split(/\s+/).filter(Boolean).map((w) => w[0]);
  return (letters.length > 1 ? letters.slice(0, 2).join("") : s.name.slice(0, 2)).toUpperCase();
}
