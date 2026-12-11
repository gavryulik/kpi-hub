import { motion } from "motion/react";
import { useState, type KeyboardEvent } from "react";
import FormDialog from "@/components/app/FormDialog";
import FormField from "@/components/app/FormField";
import NumberField from "@/components/app/NumberField";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { formatCount, formatNumber, t } from "@/i18n/uk";
import { planBulk, type BulkEntry } from "@/lib/bulk";
import { sumMax } from "@/lib/grading";
import type { GradingItem, GradingKind } from "@/lib/types";

export type BulkResult = BulkEntry & { maxPoints: number };

const valid = (v: number | null): v is number => v !== null && v > 0 && v <= 100;
// Enter in a points box only confirms the number, it must not create everything
const noSubmit = (e: KeyboardEvent) => { if (e.key === "Enter") e.preventDefault(); };

/** Preview of «ПР 1–5»: one row per element with its own maximum, and where the РСО total ends up. */
export default function BulkDialog<K extends GradingKind>({
  prefix, numbers, mode, kinds, kindLabel, initialKind, defaultMax, works = [], items, limit = 100, note, busy, onCreate, onClose,
}: {
  prefix: string;
  numbers: number[];
  mode: "works" | "items";
  kinds: K[];
  kindLabel: (kind: K) => string;
  initialKind: K;
  defaultMax: number;
  works?: { kind: string; number: number | null; title: string }[];
  /** Items already in the РСО; null when the subject has none. */
  items: GradingItem[] | null;
  /** What the maxima should add up to: 100, or the part of a combined grading. */
  limit?: number;
  note?: string;
  busy?: boolean;
  onCreate: (kind: K, entries: BulkResult[]) => void;
  onClose: () => void;
}) {
  const [kind, setKind] = useState<K>(initialKind);
  const [each, setEach] = useState<number | null>(defaultMax);
  const [own, setOwn] = useState<Record<string, number | null>>({});

  const { entries, skipped } = planBulk({ prefix, numbers, kind, mode, works, itemNames: (items ?? []).map((i) => i.name) });
  const maxOf = (name: string) => (name in own ? own[name] : each);
  const total = entries.reduce((s, e) => s + (maxOf(e.name) ?? 0), 0);
  const sum = sumMax(items ?? []) + total;
  const left = limit - sum;
  const ready = entries.length > 0 && entries.every((e) => valid(maxOf(e.name)));

  return (
    <FormDialog
      title={t("bulk.title")}
      onClose={onClose}
      onSubmit={() => onCreate(kind, entries.map((e) => ({ ...e, maxPoints: maxOf(e.name)! })))}
      busy={busy}
      canSubmit={ready}
      submitLabel={t("bulk.createAll")}
    >
      <div className="grid grid-cols-[minmax(0,1fr)_7rem] gap-3">
        <FormField label={t("assignments.kind")}>
          <Select value={kind} onValueChange={(v) => setKind(v as K)}>
            <SelectTrigger className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>
              {kinds.map((k) => <SelectItem key={k} value={k}>{kindLabel(k)}</SelectItem>)}
            </SelectContent>
          </Select>
        </FormField>
        <FormField label={t("bulk.each")}>
          <NumberField
            aria-label={t("bulk.each")} min={0} step={0.5} value={each} onKeyDown={noSubmit}
            onChange={(v) => { setEach(v); setOwn({}); }}
          />
        </FormField>
      </div>

      {entries.length > 0 && (
        <ul className="max-h-[38vh] divide-y overflow-y-auto rounded-lg border">
          {entries.map((e, i) => (
            <motion.li
              key={e.name}
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.16, delay: Math.min(i, 8) * 0.02 }}
              className="flex items-center gap-3 py-1.5 pr-2 pl-3"
            >
              <span className="min-w-0 flex-1 truncate text-sm" title={e.name}>{e.name}</span>
              <span className="shrink-0 text-xs text-muted-foreground">{t("bulk.max")}</span>
              <NumberField
                className="w-20 shrink-0" aria-label={`${e.name}: ${t("bulk.max")}`} min={0} step={0.5}
                value={maxOf(e.name)} aria-invalid={!valid(maxOf(e.name))} onKeyDown={noSubmit}
                onChange={(v) => setOwn((o) => ({ ...o, [e.name]: v }))}
              />
            </motion.li>
          ))}
        </ul>
      )}

      <div className="grid gap-1 text-sm" role="status">
        {skipped.length > 0 && (
          <p className="break-words text-warning">{t("bulk.skipped", { names: skipped.join(", ") })}</p>
        )}
        {entries.length === 0 && <p className="text-muted-foreground">{t("bulk.nothing")}</p>}
        {entries.length > 0 && (
          <p className="tabular-nums text-muted-foreground">
            {t("bulk.total", { total: formatNumber(total) })}
            {items && left >= -1e-9 && ` · ${t("bulk.left", { count: formatCount(Math.round(left * 100) / 100, "points") })}`}
          </p>
        )}
        {entries.length > 0 && items && left < -1e-9 && (
          <p className="text-warning">{t("grading.editor.sum", { sum: formatNumber(sum), max: formatNumber(limit) })}</p>
        )}
        {entries.some((e) => !valid(maxOf(e.name))) && <p className="text-destructive">{t("bulk.invalidMax")}</p>}
        {note && <p className="text-xs text-muted-foreground">{note}</p>}
      </div>
    </FormDialog>
  );
}
