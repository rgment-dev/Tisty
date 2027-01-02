import type { MirrorCard, PlaceCard } from "tisty-api";
import type { Mine } from "../sdk/simulated.mjs";

export type View = Awaited<ReturnType<Mine["open"]>>;

export const FOLDER: PlaceCard = {
  place: "notes",
  title: "Notes",
  kind: "folder",
  uses: ["in"],
  once: false,
  state: "ready",
  distro: null,
  suggested: null,
};

/** One as Tisty tells it to a plugin that may not read documents: the file has no name. */
export const card = (doc: string | null, said: Partial<MirrorCard> = {}): MirrorCard => ({
  mirror: "texts",
  of: doc === null ? null : { doc },
  way: "in",
  state: doc === null ? "in-step" : "to-write",
  said: "Nothing came yet",
  may: ["run", "pause", "drop"],
  review: null,
  paused: [],
  ends:
    doc === null
      ? []
      : [
          {
            to: { place: "notes" },
            part: null,
            state: "to-write",
            why: "to-write",
            review: null,
            asks: null,
            against: null,
            changedAt: null,
            rivals: [],
            stopped: null,
            said: "",
          },
        ],
  ...said,
});

export const listed = (...items: MirrorCard[]) => ({ items, next: null });

export const answers = {
  "mirror.list": listed(),
  "places.ask": { answer: "done", items: [FOLDER] },
  "mirror.set": { answer: "done", mirrors: ["texts"], changes: [], more: false },
  "mirror.drop": { answer: "done", things: [], print: null, review: null },
} as const;

export const press = (view: View, name: string) =>
  view.getByRole("button", { name, exact: true }).click();
