import { t } from "./locales";

type DiagramKind = "mindmap" | "erDiagram" | "flowchart" | "classDiagram" | "other";

const KINDS: Record<string, DiagramKind> = {
  mindmap: "mindmap",
  erdiagram: "erDiagram",
  flowchart: "flowchart",
  graph: "flowchart",
  classdiagram: "classDiagram",
};

// Front matter, `%%` comments and `%%{init}%%` come before the word that says what a diagram is.
const kindOf = (source: string): DiagramKind => {
  let inFront = false;
  for (const raw of source.split("\n")) {
    const line = raw.trim();
    if (line === "---") {
      inFront = !inFront;
      continue;
    }
    if (inFront || !line || line.startsWith("%%")) continue;
    // A layout or version suffix (`flowchart-elk`, `stateDiagram-v2`) keeps the kind it names.
    const word = line
      .split(/[\s;]/)[0]
      .toLowerCase()
      .replace(/-(elk|v\d+)$/, "");
    return KINDS[word] ?? "other";
  }
  return "other";
};

// Front matter comes before the line that opens a diagram.
const headerAt = (lines: readonly string[], header: RegExp): number => {
  const fenced = lines[0]?.trim() === "---";
  const closing = fenced ? lines.findIndex((line, at) => at > 0 && line.trim() === "---") : -1;
  const from = closing + 1;
  return lines.findIndex((line, at) => at >= from && header.test(line));
};

// A copied diagram may hold backticks of its own, so its fence is longer than any run inside.
export const fenced = (source: string, language = "mermaid"): string => {
  const longest = Math.max(2, ...(source.match(/`+/g) ?? []).map((run) => run.length));
  const fence = "`".repeat(longest + 1);
  return `${fence}${language}\n${source}${fence}`;
};

const KIND_WORDS = {
  mindmap: "diagramDiagramMindmap",
  erDiagram: "diagramDiagramSchema",
  flowchart: "diagramDiagramFlow",
  classDiagram: "diagramDiagramClasses",
  other: "diagramDiagramOther",
} as const satisfies Record<DiagramKind, string>;

export const kindName = (source: string): string => t(KIND_WORDS[kindOf(source)]);

// Its own title, from the front matter or the `title` line many kinds take, names it best in a list.
export const titleOf = (source: string): string => {
  const front = /^\s*---[ \t]*\r?\n([\s\S]*?)\n[ \t]*---/.exec(source);
  const said = front && /^title:[ \t]*(\S.*)$/m.exec(front[1]);
  if (said) return said[1].trim().replace(/^["']|["']$/g, "");
  return /^[^\S\r\n\u2028\u2029]*(?:pie[ \t]+)?title[ \t]+(\S.*)$/m.exec(source)?.[1].trim() ?? "";
};

// The line after the header tells two diagrams of one kind apart in a list.
export const firstWords = (source: string): string => {
  const lines = source.split("\n");
  const header = headerAt(lines, /^\s*[^\s%]/);
  return (
    lines
      .slice(header + 1)
      .find((line) => line.trim() && !/^\s*%%/.test(line))
      ?.trim() ?? ""
  );
};

// Counted as the core counts, since the diagram window finds its block by both.
export interface Fence {
  readonly at: number;
  readonly source: string;
}

// The core starts a fence after quote and list marks, and four spaces make indented code instead.
const OPENING =
  /^((?: {0,3}> ?)*(?: {0,3}(?:[-*+]|\d{1,9}[.)])[ \t]+| {0,3}))(`{3,}|~{3,})[ \t]*([^\s`]*)/;
const QUOTED = /^(?: {0,3}> ?)*/;
const MARKED = /^ {0,3}(?:[-*+]|\d{1,9}[.)])/;
const DIAGRAM = /^(mermaid|mmd)$/;

// The core drops quote marks and item indent, and ends an unclosed block where they end (null).
const insideOf = (lead: string) => {
  const quotes = (lead.match(/>/g) ?? []).length;
  const own = lead.replace(QUOTED, "");
  const width = own.length;
  const indent = new RegExp(`^ {0,${width}}`);
  const item = MARKED.test(own);
  return (line: string): string | null => {
    let rest = line;
    for (let one = 0; one < quotes; one++) {
      if (!/^ {0,3}>/.test(rest)) return null;
      rest = rest.replace(/^ {0,3}> ?/, "");
    }
    if (item && rest.trim() && !rest.startsWith(" ".repeat(width))) return null;
    return rest.replace(indent, "");
  };
};

export const fencesOf = (text: string, language?: string): Fence[] => {
  const lines = text.replace(/\r/g, "").replace(/\n$/, "").split("\n");
  const sized = new TextEncoder();
  const found: Fence[] = [];
  let bytes = 0;
  let at = 0;
  const next = () => {
    bytes += sized.encode(lines[at]).length + 1;
    at++;
  };
  while (at < lines.length) {
    const open = OPENING.exec(lines[at]);
    const start = bytes + sized.encode(open?.[1] ?? "").length;
    next();
    if (!open) continue;
    const mark = open[2];
    const inside = insideOf(open[1]);
    const closing = new RegExp(`^ {0,3}${mark[0]}{${mark.length},}\\s*$`);
    const inner: string[] = [];
    const lineNow = () => (at < lines.length ? inside(lines[at]) : null);
    let rest = lineNow();
    while (rest !== null && !closing.test(rest)) {
      inner.push(`${rest}\n`);
      next();
      rest = lineNow();
    }
    if (rest !== null) next();
    if (language ? open[3] === language : DIAGRAM.test(open[3]))
      found.push({ at: start, source: inner.join("") });
  }
  return found;
};

// The block the text before did not have at its place is the one just written, even beside a twin.
export const freshFence = (
  before: string,
  after: string,
  source: string,
  language?: string,
): { nth: number; fence: Fence } | null => {
  const was = fencesOf(before, language);
  const now = fencesOf(after, language);
  const nth = now.findIndex((one, at) => one.source === source && was[at]?.source !== source);
  return nth < 0 ? null : { nth, fence: now[nth] };
};
