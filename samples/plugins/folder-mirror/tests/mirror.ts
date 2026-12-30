import type { MirrorCard, PlaceCard, Settled } from "tisty-api";
import type { Mine } from "../sdk/simulated.mjs";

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
  new: false,
  ends: [
    {
      to: { place: "notes", file },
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

const settled: Settled = { answer: "done", things: [], print: null, review: null };

export const answers = {
  "places.list": { items: [] as PlaceCard[], next: null },
  "mirror.list": { items: [] as MirrorCard[], next: null },
  "settings.get": { folder: FOLDER },
  "places.ask": { answer: "done", items: [target()] },
  "mirror.set": { answer: "done", mirrors: ["folder"], changes: [], more: false },
  "mirror.run": { answer: "done", changes: [], more: false },
  "mirror.pause": settled,
  "mirror.drop": settled,
  "reviews.open": { answer: "done" },
} as const;

/** The view with this folder to write in and these files. */
export async function mirroring(
  mine: Mine,
  places: readonly PlaceCard[],
  cards: readonly MirrorCard[],
): Promise<View> {
  const view = await mine.open("view.html");
  await mine.change(view, "places.list", { items: places, next: null });
  await mine.change(view, "mirror.list", { items: cards, next: null });
  return view;
}

export const press = (view: View, name: string) =>
  view.getByRole("button", { name, exact: true }).click();
