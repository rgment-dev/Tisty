import type { MirrorCard, PlaceCard } from "tisty-api";
import type { Mine } from "../sdk/simulated.mjs";

export type View = Awaited<ReturnType<Mine["open"]>>;

export const DOC = "2026-01-01-trip.md";

export const source = (said: Partial<PlaceCard> = {}): PlaceCard => ({
  place: "logs",
  title: "Logs",
  kind: "folder",
  uses: ["in"],
  once: false,
  state: "ready",
  distro: null,
  suggested: null,
  ...said,
});

export const card = (said: Partial<MirrorCard> = {}, file = "2026/trip.jsonl"): MirrorCard => ({
  mirror: "conversations",
  of: { doc: DOC },
  way: "in",
  state: "in-step",
  said: "Up to date",
  may: ["pause", "drop"],
  review: null,
  paused: [],
  ends: [
    {
      to: { place: "logs", file },
      part: null,
      state: "in-step",
      why: "in-step",
      review: null,
      asks: null,
      against: null,
      changedAt: null,
      rivals: [],
      stopped: null,
      said: "Up to date",
    },
  ],
  ...said,
});

/** One as Tisty tells it to a plugin that may not read documents: its file has no name. */
export const unnamed = (doc: string): MirrorCard => {
  const [end] = card().ends;
  return card({ of: { doc }, ends: end ? [{ ...end, to: { place: "logs" } }] : [] });
};

export const line = (role: string, text: string): string => JSON.stringify({ role, text });

export const answers = {
  "places.list": { items: [source()], next: null },
  "mirror.list": { items: [] as MirrorCard[], next: null },
  "places.ask": { answer: "done", items: [source()] },
  "mirror.set": { answer: "done", mirrors: ["conversations"], changes: [], more: false },
  "mirror.drop": { answer: "done", things: [], print: null, review: null },
} as const;

export const press = (view: View, name: string) =>
  view.getByRole("button", { name, exact: true }).click();
