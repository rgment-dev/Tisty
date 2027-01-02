import type {
  MirrorCard,
  MirrorPaused,
  PausedBy,
  PlaceCard,
  Settled,
  VersionCard,
} from "tisty-api";
import type { Mine } from "../sdk/simulated.mjs";

export type View = Awaited<ReturnType<Mine["open"]>>;

export const DOC = "2026-01-01-trip.md";
export const FOLDER = "01K00000000000000000000001";

export const target = (said: Partial<PlaceCard> = {}): PlaceCard => ({
  place: "notes",
  title: "Notes",
  kind: "folder",
  uses: ["in", "out"],
  once: false,
  state: "ready",
  distro: null,
  suggested: null,
  ...said,
});

export const card = (said: Partial<MirrorCard> = {}, file = "Trip.md"): MirrorCard => ({
  mirror: "folder",
  of: { doc: file === "Trip.md" ? DOC : `${file}-doc.md` },
  way: "both",
  state: "in-step",
  said: "Up to date",
  may: ["pause", "drop"],
  review: null,
  paused: [],
  ends: [
    {
      to: { place: "notes", file },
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

/** A pause of the whole mirror. */
export const whole = (by: PausedBy): MirrorPaused => ({ by, of: null, place: null });

/** One as Tisty tells it to a plugin that may not read documents: its file has no name. */
export const unnamed = (doc: string): MirrorCard => {
  const [end] = card().ends;
  return card({ of: { doc }, ends: end ? [{ ...end, to: { place: "notes" } }] : [] });
};

export const version = (id: string, said: Partial<VersionCard> = {}): VersionCard => ({
  of: { doc: DOC, version: id },
  at: "2026-01-02T10:00:00Z",
  by: null,
  bytes: 12,
  first: false,
  name: null,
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
  "reviews.open": { answer: "done", things: [] },
  "history.list": {
    items: [version("v2", { name: "Before the trip" }), version("v1")],
    next: null,
  },
  "history.restore": settled,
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
