import type { LiveWatchArgs, MirrorCard, PlaceCard, Settled } from "tisty-api";
import { eventually, type Mine } from "../sdk/simulated.mjs";

export type View = Awaited<ReturnType<Mine["open"]>>;

export const FOLDER = "01K00000000000000000000001";

export const target = (said: Partial<PlaceCard> = {}): PlaceCard => ({
  place: "notes",
  title: "Notes",
  kind: "folder",
  uses: ["out"],
  once: false,
  state: "ready",
  ...said,
});

export const card = (said: Partial<MirrorCard> = {}, file = "Trip.md"): MirrorCard => ({
  mirror: "folder",
  of: { doc: `${file}-doc.md` },
  way: "out",
  state: "in-step",
  said: "Up to date",
  may: ["run", "pause", "drop"],
  review: null,
  ends: [
    {
      to: { place: "notes", file },
      part: null,
      state: "in-step",
      against: null,
      said: "Up to date",
    },
  ],
  ...said,
});

const settled: Settled = { answer: "done", things: [], print: null, review: null };

export const answers = {
  "live.watch": ({ method }: LiveWatchArgs) => ({ watch: method }),
  "settings.get": { folder: FOLDER },
  "places.ask": { answer: "done", items: [target()] },
  "mirror.set": { answer: "done", mirrors: ["folder"], changes: [], more: false },
  "mirror.run": { answer: "done", changes: [], more: false },
  "mirror.pause": settled,
  "mirror.drop": settled,
  "reviews.open": { answer: "done" },
} as const;

export const told = (
  mine: Mine,
  view: View,
  watch: "mirror.list" | "places.list",
  items: readonly (MirrorCard | PlaceCard)[],
) => mine.ask(view, "live.changed", { watch, kind: "whole", value: { items, next: null } });

/** The view with this folder to write in and these files. */
export async function mirroring(
  mine: Mine,
  places: readonly PlaceCard[],
  cards: readonly MirrorCard[],
): Promise<View> {
  const view = await mine.open("view.html");
  await eventually(() => mine.asked("live.watch").length === 2, "it watches both");
  await told(mine, view, "places.list", places);
  await told(mine, view, "mirror.list", cards);
  return view;
}

export const press = (view: View, name: string) =>
  view.getByRole("button", { name, exact: true }).click();
