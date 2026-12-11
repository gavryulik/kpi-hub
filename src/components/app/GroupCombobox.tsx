import { Check } from "lucide-react";
import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { Input } from "@/components/ui/input";
import { t } from "@/i18n/uk";
import { api } from "@/lib/api";
import { ensureGroups } from "@/lib/scheduleSync";
import type { KpiGroup } from "@/lib/types";
import { cn } from "@/lib/utils";

/**
 * Group input with suggestions from the KPI group list (cached in SQLite).
 * Matching ignores case and Latin/Cyrillic look-alikes. Free text stays allowed
 * (e.g. a group missing from the list) but is flagged when it is not a known group.
 */
export default function GroupCombobox({
  id, value, groupId, onChange,
}: { id?: string; value: string; groupId: number | null; onChange: (name: string, groupId: number | null) => void }) {
  const listId = useId();
  const [available, setAvailable] = useState<boolean | null>(null);
  const [results, setResults] = useState<KpiGroup[]>([]);
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [notFound, setNotFound] = useState(false);
  const query = useRef(0);

  useEffect(() => {
    ensureGroups().then(setAvailable).catch(() => setAvailable(false));
  }, []);

  async function search(text: string) {
    const q = ++query.current;
    const found = text.trim() ? await api.searchGroups(text).catch(() => []) : [];
    if (q === query.current) { setResults(found); setActive(0); }
  }

  function type(text: string) {
    onChange(text, null);
    setNotFound(false);
    setOpen(true);
    search(text);
  }

  function pick(g: KpiGroup) {
    onChange(g.name, g.id);
    setNotFound(false);
    setOpen(false);
  }

  async function blur() {
    setTimeout(() => setOpen(false), 120);
    if (groupId || !value.trim() || !available) return;
    const exact = await api.findGroup(value).catch(() => null);
    if (exact) pick(exact);
    else setNotFound(true);
  }

  function keys(e: KeyboardEvent<HTMLInputElement>) {
    if (!open || results.length === 0) return;
    if (e.key === "ArrowDown") { e.preventDefault(); setActive((i) => (i + 1) % results.length); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setActive((i) => (i - 1 + results.length) % results.length); }
    else if (e.key === "Enter") { e.preventDefault(); pick(results[active]); }
    else if (e.key === "Escape") { e.preventDefault(); setOpen(false); }
  }

  const showList = open && results.length > 0;

  return (
    <div className="relative">
      <Input
        id={id}
        role="combobox"
        aria-expanded={showList}
        aria-controls={listId}
        aria-autocomplete="list"
        aria-activedescendant={showList ? `${listId}-${active}` : undefined}
        aria-invalid={notFound || undefined}
        autoComplete="off"
        spellCheck={false}
        placeholder={t("schedule.groupPlaceholder")}
        value={value}
        onChange={(e) => type(e.target.value)}
        onFocus={() => value && search(value).then(() => setOpen(true))}
        onBlur={blur}
        onKeyDown={keys}
        className={cn(groupId && "pr-8")}
      />
      {groupId && <Check className="pointer-events-none absolute top-2 right-2.5 size-4 text-success" />}
      {showList && (
        <ul
          id={listId}
          role="listbox"
          className="absolute z-50 mt-1 max-h-64 w-full overflow-auto rounded-lg border bg-popover p-1 text-popover-foreground shadow-md"
        >
          {results.map((g, i) => (
            <li
              key={g.id}
              id={`${listId}-${i}`}
              role="option"
              aria-selected={i === active}
              onMouseDown={(e) => { e.preventDefault(); pick(g); }}
              onMouseEnter={() => setActive(i)}
              className={cn(
                "flex cursor-pointer items-center justify-between gap-3 rounded-md px-2 py-1.5 text-sm",
                i === active && "bg-accent text-accent-foreground",
              )}
            >
              <span className="font-medium">{g.name}</span>
              <span className="text-xs text-muted-foreground">{g.faculty}</span>
            </li>
          ))}
        </ul>
      )}
      {notFound && <p className="mt-1.5 text-xs text-destructive">{t("schedule.errors.groupNotFound", { name: value.trim() })}</p>}
      {available === false && !notFound && <p className="mt-1.5 text-xs text-muted-foreground">{t("schedule.groupsUnavailable")}</p>}
    </div>
  );
}
