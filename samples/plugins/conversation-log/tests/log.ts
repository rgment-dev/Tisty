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
  may: ["run", "pause", "drop"],
  review: null,
  new: false,
  ends: [
    {
      to: { place: "logs", file },
      part: null,
      state: "in-step",
      against: null,
      changedAt: null,
      rivals: [],
      said: "Up to date",
    },
  ],
  ...said,
});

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
