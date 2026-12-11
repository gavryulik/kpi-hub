import { Dialog as DialogPrimitive } from "radix-ui";
import { AlarmClock, FileText, GraduationCap, Link2, ListChecks, PanelRight, Search } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { StatusPill } from "@/components/app/StatusBadge";
import { Badge } from "@/components/ui/badge";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { t } from "@/i18n/uk";
import { api, errorMessage } from "@/lib/api";
import { subjectFill } from "@/lib/color";
import { formatDateTime } from "@/lib/date";
import { assignmentParts } from "@/lib/deadlines";
import { appPages, groupHits, hitRoute, moveSelection, recentSubjects } from "@/lib/search";
import { useSubjects } from "@/lib/subjects";
import type { Kind, SearchHit, Status } from "@/lib/types";
import { cn } from "@/lib/utils";

const blank = { subjectId: null, kind: null, number: null, status: null, date: null, path: null, archived: false };

/** The search window: a field and grouped results; arrows move, Enter opens, Esc closes. */
export default function SearchDialog({ onClose }: { onClose: () => void }) {
  const { subjects, byId } = useSubjects();
  const navigate = useNavigate();
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<{ query: string; hits: SearchHit[] } | null>(null);
  const [selected, setSelected] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const typed = query.trim();

  useEffect(() => {
    setSelected(0);
    if (!typed) return setFound(null);
    let live = true; // a slower answer to an earlier query must not win
    api.search(typed, appPages())
      .then((hits) => live && setFound({ query: typed, hits }))
      .catch((e) => live && console.error("search failed", errorMessage(e)));
    return () => { live = false; };
  }, [typed]);

  // before anything is typed: the subjects opened lately and the sections
  const idle: { title: string; hits: SearchHit[] }[] = [
    {
      title: t("search.recent"),
      hits: recentSubjects()
        .flatMap((id) => subjects.filter((s) => s.id === id))
        .map((s) => ({ ...blank, group: "subject" as const, id: s.id, title: s.name })),
    },
    {
      title: t("search.quick"),
      hits: appPages().map((p, id) => ({ ...blank, group: "page" as const, id, title: p.title, path: p.path })),
    },
  ].filter((g) => g.hits.length > 0);
  const groups = !typed ? idle : groupHits(found?.hits ?? []);
  const flat = groups.flatMap((g) => g.hits);

  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [selected, found]);

  function open(hit: SearchHit) {
    onClose();
    navigate(hitRoute(hit));
  }

  function onKeyDown(e: React.KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      setSelected((i) => moveSelection(i, e.key === "ArrowDown" ? 1 : -1, flat.length));
    } else if (e.key === "Enter" && !e.nativeEvent.isComposing && flat[selected]) {
      e.preventDefault();
      open(flat[selected]);
    }
  }

  function row(hit: SearchHit) {
    const subject = hit.subjectId === null ? undefined : byId(hit.subjectId);
    const owner = subject && <span className="max-w-32 shrink-0 truncate text-xs text-muted-foreground">{subject.shortName || subject.name}</span>;
    const icon = "size-4 shrink-0 text-muted-foreground";
    const name = (text: string) => <span className="min-w-0 flex-1 truncate">{text}</span>;
    switch (hit.group) {
      case "subject": {
        const s = byId(hit.id);
        return (
          <>
            <span className="mx-[3px] size-2.5 shrink-0 rounded-[3px]" style={{ background: s && subjectFill(s.color) }} />
            {name(hit.title)}
            <span className="max-w-48 shrink-0 truncate text-xs text-muted-foreground">{s?.teachers.join(", ")}</span>
          </>
        );
      }
      case "work": {
        const { head, topic } = assignmentParts({ kind: hit.kind as Kind, number: hit.number, title: hit.title } as Parameters<typeof assignmentParts>[0]);
        return (
          <>
            <ListChecks className={icon} />
            <span className="flex min-w-0 flex-1 items-baseline gap-2">
              <span className="shrink-0">{head}</span>
              <span className="truncate text-muted-foreground">{topic}</span>
            </span>
            {owner}
            <StatusPill status={hit.status as Status} />
          </>
        );
      }
      case "deadline":
        return (
          <>
            <AlarmClock className={icon} />
            {name(hit.title)}
            {owner}
            {hit.date && <span className="shrink-0 text-xs text-muted-foreground">{formatDateTime(hit.date)}</span>}
          </>
        );
      case "material":
        return <>{hit.kind === "link" ? <Link2 className={icon} /> : <FileText className={icon} />}{name(hit.title)}{owner}</>;
      case "exam":
        return (
          <>
            <GraduationCap className={icon} />
            {name(hit.title)}
            {hit.date && <span className="shrink-0 text-xs text-muted-foreground">{formatDateTime(hit.date)}</span>}
          </>
        );
      case "page":
        return <><PanelRight className={icon} />{name(hit.title)}</>;
    }
  }

  let index = -1;
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent
        showCloseButton={false} aria-describedby={undefined} onKeyDown={onKeyDown}
        className="h-[min(30rem,80vh)] grid-rows-[auto_minmax(0,1fr)] gap-0 overflow-hidden p-0 sm:max-w-xl"
      >
        <DialogPrimitive.Title className="sr-only">{t("search.title")}</DialogPrimitive.Title>
        <div className="flex items-center gap-2.5 border-b px-4">
          <Search className="size-4 shrink-0 text-muted-foreground" />
          <input
            autoFocus value={query} onChange={(e) => setQuery(e.target.value)} maxLength={100}
            placeholder={t("search.placeholder")} aria-label={t("search.title")}
            role="combobox" aria-expanded aria-controls="search-results"
            aria-activedescendant={flat[selected] ? `search-hit-${selected}` : undefined}
            spellCheck={false} autoComplete="off"
            className="h-12 w-full bg-transparent text-sm outline-none placeholder:text-muted-foreground"
          />
        </div>
        <div ref={list} id="search-results" role="listbox" aria-label={t("search.title")} className="overflow-y-auto p-2">
          {typed && found?.query === typed && flat.length === 0 && (
            <p className="px-3 py-8 text-center text-sm text-muted-foreground">{t("search.nothing")}</p>
          )}
          {groups.map((g) => (
            <div key={g.title} role="group" aria-label={g.title}>
              <div className="px-2 pt-2 pb-1 text-xs font-medium text-muted-foreground">{g.title}</div>
              {g.hits.map((hit) => {
                const i = ++index;
                return (
                  <button
                    key={`${hit.group}-${hit.id}`} id={`search-hit-${i}`} type="button" role="option" aria-selected={i === selected}
                    tabIndex={-1} onMouseMove={() => setSelected(i)} onClick={() => open(hit)}
                    className={cn("flex h-9 w-full items-center gap-2.5 rounded-md px-2 text-left text-[13px] outline-none", i === selected && "bg-accent")}
                  >
                    {row(hit)}
                    {hit.archived && <Badge variant="outline" className="shrink-0 text-muted-foreground">{t("search.archived")}</Badge>}
                  </button>
                );
              })}
            </div>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  );
}
