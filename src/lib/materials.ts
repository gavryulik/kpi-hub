import { formatCount, t } from "@/i18n/uk";
import { MATERIAL_CATEGORIES, type Material, type MaterialCategory, type MaterialsSummary } from "./types";

const oneDecimal = new Intl.NumberFormat("uk-UA", { maximumFractionDigits: 1 });

/** 1,5 КБ · 84,2 МБ · 1,3 ГБ (bytes below 1 КБ stay in «Б»). */
export function formatBytes(n: number): string {
  if (n < 1024) return `${n} Б`;
  const units = ["КБ", "МБ", "ГБ"];
  let value = n / 1024;
  let i = 0;
  // 1023,96 КБ would round to «1024 КБ» — show it as 1 МБ instead
  while (i < units.length - 1 && Math.round(value * 10) / 10 >= 1024) {
    value /= 1024;
    i++;
  }
  return `${oneDecimal.format(value)} ${units[i]}`;
}

/** Lowercase extension without the dot, "" when there is none. */
export function extensionOf(name: string | null): string {
  if (!name) return "";
  const dot = name.lastIndexOf(".");
  return dot > 0 && dot < name.length - 1 ? name.slice(dot + 1).toLowerCase() : "";
}

export type FileIconKind = "document" | "slides" | "image" | "table" | "archive" | "video" | "audio" | "code" | "file";

const ICONS: Record<Exclude<FileIconKind, "file">, string[]> = {
  document: ["pdf", "doc", "docx", "odt", "rtf", "txt", "md", "tex"],
  slides: ["ppt", "pptx", "odp", "key"],
  image: ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "heic", "tif", "tiff"],
  table: ["xls", "xlsx", "ods", "csv"],
  archive: ["zip", "rar", "7z", "tar", "gz"],
  video: ["mp4", "mov", "avi", "mkv", "webm"],
  audio: ["mp3", "wav", "m4a", "ogg", "flac"],
  code: ["c", "h", "cpp", "hpp", "py", "java", "rs", "ts", "go", "cs"],
};

export function iconKindFor(ext: string): FileIconKind {
  for (const [kind, list] of Object.entries(ICONS)) if (list.includes(ext)) return kind as FileIconKind;
  return "file";
}

export interface MaterialGroup {
  category: MaterialCategory;
  items: Material[];
}

/**
 * Materials grouped by category in the fixed order (lectures, practicals, labs, other), filtered by
 * title (case-insensitive, Cyrillic included). Empty groups are left out; the order inside a group
 * is kept as delivered.
 */
export function groupMaterials(items: Material[], query: string): MaterialGroup[] {
  const q = query.trim().toLocaleLowerCase("uk");
  const matches = (m: Material) => q === "" || m.title.toLocaleLowerCase("uk").includes(q);
  return MATERIAL_CATEGORIES.map((category) => ({
    category,
    items: items.filter((m) => m.category === category && matches(m)),
  })).filter((g) => g.items.length > 0);
}

/** «12 файлів · 3 посилання · 84,2 МБ» — only the non-empty parts. */
export function summaryText(s: MaterialsSummary): string {
  const parts: string[] = [];
  if (s.files > 0) parts.push(formatCount(s.files, "files"));
  if (s.links > 0) parts.push(formatCount(s.links, "links"));
  if (s.files > 0) parts.push(formatBytes(s.totalSize));
  return parts.join(" · ");
}

export function linkHost(url: string): string {
  try {
    return new URL(url).host.replace(/^www\./, "");
  } catch {
    return url;
  }
}

export const categoryLabel = (c: MaterialCategory) => t(`materials.categories.${c}`);

const LAST_CATEGORY_KEY = "materials.lastCategory";

/** The group chosen last time in «Додати файли»; «Лекції» when there is none (or storage is unavailable). */
export function readLastCategory(): MaterialCategory {
  try {
    const v = localStorage.getItem(LAST_CATEGORY_KEY);
    if (v && (MATERIAL_CATEGORIES as string[]).includes(v)) return v as MaterialCategory;
  } catch {
    /* storage may be blocked */
  }
  return "lecture";
}

export function saveLastCategory(c: MaterialCategory) {
  try {
    localStorage.setItem(LAST_CATEGORY_KEY, c);
  } catch {
    /* a per-viewer convenience only */
  }
}

/** «Вже є: Лекція 1 (Лекції)» — names the material that is already there. */
export function duplicateMessage(existing: Material): string {
  return t("materials.alreadyThere", { name: existing.title, group: categoryLabel(existing.category) });
}

export interface ReportMessage {
  kind: "success" | "warning" | "error";
  text: string;
}

/** What to tell the user after adding files: what was added, what was skipped as a duplicate, what was refused. */
export function reportMessages(r: {
  added: Material[];
  duplicates: { name: string; existing: Material }[];
  failed: { name: string; message: string }[];
}): ReportMessage[] {
  const out: ReportMessage[] = [];
  if (r.added.length > 0) out.push({ kind: "success", text: t("materials.added", { count: formatCount(r.added.length, "materials") }) });
  for (const d of r.duplicates) out.push({ kind: "warning", text: duplicateMessage(d.existing) });
  for (const f of r.failed) out.push({ kind: "error", text: t("materials.addFailed", { name: f.name, message: f.message }) });
  return out;
}

/**
 * Extra sentence for the «delete subject» confirmation, or null when the subject has no materials:
 * «У предмета 3 матеріали (84,2 МБ). Їх буде видалено разом з файлами.»
 */
export function deleteSubjectWarning(s: MaterialsSummary): string | null {
  const total = s.files + s.links;
  if (total === 0) return null;
  const size = s.files > 0 ? ` (${formatBytes(s.totalSize)})` : "";
  return t("confirm.deleteSubjectMaterials", { count: formatCount(total, "materials"), size });
}
