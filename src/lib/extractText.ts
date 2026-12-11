/** Local text extraction for syllabus files — nothing leaves the computer. */
import { t } from "@/i18n/uk";

export const MAX_FILE_BYTES = 20 * 1024 * 1024;
/** Fewer characters than this in a PDF means a scan without a text layer. */
export const MIN_TEXT_CHARS = 40;

export class ExtractError extends Error {}

export type FileKind = "pdf" | "docx" | "text";

export function fileKind(name: string, mime = ""): FileKind | null {
  const n = name.toLowerCase();
  if (n.endsWith(".pdf") || mime === "application/pdf") return "pdf";
  if (n.endsWith(".docx") || mime.includes("wordprocessingml")) return "docx";
  if (n.endsWith(".txt") || n.endsWith(".md") || mime.startsWith("text/")) return "text";
  return null;
}

/** Collapses runs of spaces and blank lines and trims, keeping paragraph breaks. */
export function normalizeText(s: string): string {
  return s
    .replace(/\r\n?/g, "\n")
    .replace(/[ \t ]+/g, " ")
    .replace(/ ?\n ?/g, "\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

async function pdfText(data: ArrayBuffer): Promise<string> {
  // The legacy build runs on older WebViews too; the worker is bundled by Vite as a separate asset.
  const pdfjs = await import("pdfjs-dist/legacy/build/pdf.mjs");
  const workerUrl = (await import("pdfjs-dist/legacy/build/pdf.worker.min.mjs?url")).default;
  pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;
  const doc = await pdfjs.getDocument({ data: new Uint8Array(data) }).promise;
  const pages: string[] = [];
  for (let i = 1; i <= doc.numPages; i++) {
    const content = await (await doc.getPage(i)).getTextContent();
    let line = "";
    for (const item of content.items) {
      if (!("str" in item)) continue;
      line += item.str;
      if (item.hasEOL) line += "\n";
      else if (item.str && !item.str.endsWith(" ")) line += " ";
    }
    pages.push(line);
  }
  return pages.join("\n\n");
}

async function docxText(data: ArrayBuffer): Promise<string> {
  const mammoth = await import("mammoth");
  return (await mammoth.extractRawText({ arrayBuffer: data })).value;
}

/** Text of a PDF / DOCX / plain text file. Throws ExtractError with a Ukrainian message. */
export async function extractText(file: File): Promise<string> {
  const kind = fileKind(file.name, file.type);
  if (!kind) throw new ExtractError(t("syllabus.badFile"));
  if (file.size > MAX_FILE_BYTES) throw new ExtractError(t("syllabus.tooBig"));
  let raw: string;
  try {
    raw = kind === "text" ? await file.text() : kind === "pdf" ? await pdfText(await file.arrayBuffer()) : await docxText(await file.arrayBuffer());
  } catch (e) {
    console.error("extractText failed", e);
    throw new ExtractError(t("syllabus.readFailed"));
  }
  const text = normalizeText(raw);
  if (text.length < MIN_TEXT_CHARS) throw new ExtractError(t("syllabus.scanned"));
  return text;
}
