import type { Activity, DocEntries, DocEntry, DraftCard, Settled } from "tisty-api";
import { eventually, type Mine } from "../sdk/simulated.mjs";
import { KIND } from "../src/core/days.ts";

export type View = Awaited<ReturnType<Mine["open"]>>;

export const DOC = "2026-01-01-voice.md";
export const TODAY = "2026-01-07";
const CITE = "![](walk.mp3)";

export const entry = (day: string | null, name = day ?? "0"): DocEntry => ({
  entry: name,
  heading: day,
  level: 2,
  day,
  pieces: [],
});

export const listed = (days: string[], print = "p1"): DocEntries => ({
  items: days.map((day) => entry(day)),
  next: null,
  print,
});

export const settled: Settled = { answer: "done", things: [], print: "p2", review: null };

export const draft = (text: string, kind = KIND): DraftCard => ({
  draft: "d1",
  to: { kind },
  text,
  at: "2026-01-01T10:00:00Z",
  state: "same",
});

const file = {
  place: "file",
  title: "walk.mp3",
  kind: "files",
  uses: ["read"],
  once: true,
  state: "ready",
} as const;

const day = (name: string, changes: number) => ({
  day: name,
  changes,
  reads: 0,
  runs: 0,
  failed: 0,
  words: null,
});
const activity: Activity = {
  of: { doc: DOC },
  days: [day("2026-01-05", 2), day("2026-01-06", 0), day("2026-01-07", 1)],
  latest: [],
  now: [],
  notes: [],
  score: null,
};

/** Each day drawn as a player and a link, one day to a page. */
const draw = ({ entries, after }: { entries?: readonly string[]; after?: string }) => {
  const at = Number(after ?? 0);
  const name = entries?.[at] ?? "";
  const html = `<section data-entry="${name}"><audio controls></audio><a href="#" data-link="7">Said on ${name}</a></section>`;
  return {
    items: [{ entry: name, html }],
    next: at + 1 < (entries?.length ?? 0) ? String(at + 1) : null,
  };
};

export const answers = {
  "live.watch": { watch: "notes" },
  "docs.draw": draw,
  "drafts.get": { items: [] as DraftCard[], next: null },
  "drafts.hold": ({ text }: { text: string }) => draft(text),
  "drafts.save": settled,
  "drafts.drop": settled,
  "places.ask": { answer: "done", items: [file] },
  "files.add": { answer: "done", things: [], cite: CITE },
  "activity.get": activity,
} as const;

export const told = (mine: Mine, view: View, value: DocEntries) =>
  mine.ask(view, "live.changed", { watch: "notes", kind: "whole", value });

/** The sheet with notes on these days. */
export async function noting(mine: Mine, days: string[] = []): Promise<View> {
  const view = await mine.open("sheet.html", { sheet: { doc: DOC, today: TODAY, writable: true } });
  await eventually(() => mine.asked("drafts.get").length === 1, "it looks for what was left");
  await told(mine, view, listed(days));
  return view;
}

export const press = (view: View, name: string) =>
  view.getByRole("button", { name, exact: true }).click();
