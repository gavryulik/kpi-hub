/**
 * A work is already labelled «{type} №{number}», so its topic must not say that again.
 * The same rules live in `topic_of` (src-tauri/src/topic.rs) — keep them in step.
 */
import { kindAliases } from "./bulk";

/** «ПР-1» is «Практична №1»? With no number the type word alone is the label. */
function repeatsLabel(kind: string, number: number | null, text: string): boolean {
  let head = text.trim().replace(/\.+$/, "");
  if (number !== null) {
    const m = /^(.*?)[\s\-‐‑–—]*(?:[№#]\s*)?(\d+)$/.exec(head);
    if (!m || Number(m[2]) !== number) return false;
    head = m[1];
  }
  return kindAliases(kind).includes(head.toLowerCase().replace(/[\s.№#]/g, ""));
}

/** The part of the topic worth showing next to the label. */
export function topicOf(kind: string, number: number | null, title: string): string {
  const topic = title.trim();
  if (repeatsLabel(kind, number, topic)) return "";
  // «Практична 3. Тема» → «Тема»
  const m = /^(.+?\d+)\s*(?:[.:]|\s[-–—]\s)\s*(\D.*)$/.exec(topic);
  return m && repeatsLabel(kind, number, m[1]) ? m[2].trim() : topic;
}
