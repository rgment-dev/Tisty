import type { DocCard, DocRead, DraftCard, FileRead, Settled, VersionCard } from "tisty-api";
import { eventually, type Mine } from "../sdk/simulated.mjs";
import { KIND } from "../src/core/recipe.ts";

export type View = Awaited<ReturnType<Mine["open"]>>;

export const DOC = "2026-01-01-soup.md";
export const FOLDER = "01K00000000000000000000001";
export const HEADER = `---\nkind: ${KIND}\ncooked: 2026-01-02\n---\n\n`;
export const SOUP = "# Soup\n\n- Water\n- Salt\n";

export const card = (said: Partial<DocCard> = {}): DocCard => ({
  id: DOC,
  title: "Soup",
  folder: FOLDER,
  pageOf: null,
  kind: KIND,
  tags: [],
  language: null,
  createdAt: null,
  changedAt: null,
  locked: false,
  archived: false,
  flagged: false,
  ...said,
});

export const recipe = (words = SOUP, print = "p1"): DocRead => ({
  ...card(),
  body: { text: HEADER + words, cut: false },
  next: null,
  print,
  ideasFlagged: [],
});

const of = { doc: DOC };
export const settled: Settled = { answer: "done", things: [], print: "p2", review: null };
export const VERSION: VersionCard = {
  of: { doc: DOC, version: "v1" },
  name: "Before the salt",
  at: "2026-01-01T10:00:00Z",
  bytes: 10,
  by: { kind: "person", name: null },
};

export const draft = (text: string): DraftCard => ({
  draft: "d1",
  to: { of },
  text,
  at: "2026-01-01T10:00:00Z",
  state: "same",
});

const file = {
  place: "file",
  title: "stew.docx",
  kind: "files",
  uses: ["read"],
  once: true,
  state: "ready",
} as const;

const page = (text: string, next: string | null): FileRead => ({
  of: { place: "file" },
  content: { form: "markdown", text },
  print: "0",
  veiled: 0,
  unchecked: false,
  next,
});

export const answers = {
  "live.watch": ({ method }: { method: string }) => ({ watch: method }),
  "docs.createFolder": { ...settled, things: [{ folder: FOLDER }] },
  "docs.create": { id: DOC, print: "p1" },
  "docs.setFields": settled,
  "drafts.get": { items: [] as DraftCard[], next: null },
  "drafts.hold": ({ text }: { text: string }) => draft(text),
  "drafts.save": settled,
  "drafts.drop": settled,
  "places.ask": { answer: "done", items: [file] },
  "files.read": ({ after }: { after?: string }) =>
    after ? page("- Peas", null) : page("Stew\n\n", "2"),
  "files.add": { answer: "done", things: [], cite: "![](soup.png)" },
  "history.list": { items: [VERSION], next: null },
  "history.keep": settled,
  "history.restore": { ...settled, answer: "waiting" },
} as const;

export const told = (mine: Mine, view: View, watch: string, value: unknown) =>
  mine.ask(view, "live.changed", { watch, kind: "whole", value });

/** The sheet of a recipe that says this. */
export async function cooking(mine: Mine, one: DocRead = recipe()): Promise<View> {
  const view = await mine.open("sheet.html", { sheet: { doc: DOC, writable: true } });
  await eventually(() => mine.asked("live.watch").length === 1, "it watches the recipe");
  await told(mine, view, "docs.get", one);
  await eventually(() => mine.asked("drafts.get").length === 1, "it looks for what was left");
  return view;
}

/** What the first call of this name was sent. */
export const sentBy = (mine: Mine, method: "docs.create" | "drafts.hold") =>
  (mine.asked(method)[0]?.args ?? {}) as Readonly<Record<string, string>>;

export const press = (view: View, name: string) =>
  view.getByRole("button", { name, exact: true }).first().click();
