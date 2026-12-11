import ts from "typescript";
import { describe, expect, it } from "vitest";

/**
 * Texts the user sees use the plain hyphen only. Only string literals, template parts and JSX text are
 * read, so comments and the regular expressions that parse typed text (which accept every dash) are free.
 */
const DASH = /[–—]/;
/** Intentional exceptions: "path: text". */
const ALLOWED: string[] = [];

const sources = import.meta.glob<string>(["/src/**/*.{ts,tsx}", "!/src/**/*.test.{ts,tsx}"], { query: "?raw", import: "default", eager: true });
const copied = import.meta.glob<string>(["/index.html", "/src-tauri/prompts/*.md"], { query: "?raw", import: "default", eager: true });

function texts(path: string, code: string): string[] {
  const out: string[] = [];
  const visit = (node: ts.Node) => {
    if (ts.isStringLiteralLike(node) || ts.isTemplateHead(node) || ts.isTemplateMiddle(node) || ts.isTemplateTail(node) || ts.isJsxText(node)) {
      if (DASH.test(node.text)) out.push(`${path}: ${node.text.trim()}`);
    }
    ts.forEachChild(node, visit);
  };
  visit(ts.createSourceFile(path, code, ts.ScriptTarget.Latest, true, path.endsWith("x") ? ts.ScriptKind.TSX : ts.ScriptKind.TS));
  return out;
}

describe("no long dashes in texts", () => {
  it("looks at the files it should", () => {
    expect(Object.keys(sources)).toContain("/src/i18n/uk.ts");
    expect(Object.keys(copied)).toHaveLength(2);
    expect(texts("x.tsx", 'const a = `1–${2}`; <p>— {a}</p>; /—/; // —')).toHaveLength(2);
  });
  it("in the code of the interface", () => {
    expect(Object.entries(sources).flatMap(([p, c]) => texts(p, c)).filter((x) => !ALLOWED.includes(x))).toEqual([]);
  });
  it("in the page and the prompt the user copies", () => {
    const lines = Object.entries(copied).flatMap(([p, c]) =>
      c.replace(/<!--[\s\S]*?-->|\/\*[\s\S]*?\*\/|^\s*\/\/.*$/gm, "").split("\n").filter((l) => DASH.test(l)).map((l) => `${p}: ${l.trim()}`));
    expect(lines).toEqual([]);
  });
});
