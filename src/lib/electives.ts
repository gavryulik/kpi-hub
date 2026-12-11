import { t, type TextKey } from "@/i18n/uk";
import { STANDARD_SLOTS } from "./schedule";
import type { Elective, ElectiveSlot } from "./types";

/** «Пн, 3 пара · Чт, 2 пара (тиждень 1)»: where a discipline overlaps with another one. */
export function slotsText(slots: ElectiveSlot[]): string {
  const weeks = new Map<string, { day: number; start: string; in: Set<number> }>();
  for (const s of slots) {
    const key = `${s.day} ${s.start}`;
    const at = weeks.get(key) ?? { day: s.day, start: s.start, in: new Set<number>() };
    at.in.add(s.week);
    weeks.set(key, at);
  }
  return [...weeks.values()]
    .sort((a, b) => a.day - b.day || a.start.localeCompare(b.start))
    .map((s) => {
      const n = STANDARD_SLOTS.indexOf(s.start) + 1;
      const time = n > 0 ? t("electives.pairNo", { n }) : s.start;
      const text = `${t(`electives.days.d${s.day}` as TextKey)}, ${time}`;
      return s.in.size === 1 ? `${text} (${t("electives.onlyWeek", { n: [...s.in][0] })})` : text;
    })
    .join(" · ");
}

/** The window's answer: marked disciplines stay, the others get hidden. */
export function electiveAnswer(list: Elective[], marked: Set<string>) {
  return {
    shown: list.filter((e) => marked.has(e.name)).map((e) => e.name),
    hidden: list.filter((e) => !marked.has(e.name)).map((e) => e.name),
  };
}
