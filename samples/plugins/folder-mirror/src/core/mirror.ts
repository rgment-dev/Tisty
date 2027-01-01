import type { MirrorCard, MirrorMay, PausedBy, PlaceCard } from "tisty-api";

/** The folder of the computer: the last one the person chose to write in and to bring from. */
export const targetOf = (places: readonly PlaceCard[]): PlaceCard | null =>
  places.findLast(
    ({ kind, uses }) => kind === "folder" && uses.includes("in") && uses.includes("out"),
  ) ?? null;

/** Whether something can be done now, as Tisty says of each file. */
export const may = (cards: readonly MirrorCard[], what: MirrorMay): boolean =>
  cards.some((one) => one.may.includes(what));

/** Who paused the whole mirror, or null while it goes on. What the person paused, only they let go on. */
export const pausedBy = (cards: readonly MirrorCard[]): PausedBy | null =>
  cards.flatMap(({ paused }) => paused).find(({ of, place }) => of === null && place === null)
    ?.by ?? null;

/** A mirror with nothing in it yet, or with a place that waits for the person, is told in a card of its own. */
export const emptyOf = (cards: readonly MirrorCard[]): MirrorCard | undefined =>
  cards.find(
    ({ of, ends, may }) =>
      of === null && (ends.length === 0 || may.includes("place") || may.includes("set")),
  );

/** What tells one from another in the list, and the name of its file. */
export const keyOf = ({ of, ends }: MirrorCard): string => JSON.stringify(of ?? ends[0]?.to);

/** The name of its file, or null when the plugin may not read documents: it could say what is in one. */
export const fileOf = ({ ends }: MirrorCard): string | null => ends[0]?.to.file ?? null;

/** The document it keeps, or null while there is only a file. */
export const docOf = ({ of }: MirrorCard): string | null =>
  of !== null && "doc" in of ? (of.doc ?? null) : null;

/** The place the person has yet to choose on this computer, or null. */
export const lostOf = (cards: readonly MirrorCard[]): string | null =>
  cards.find((one) => one.may.includes("place"))?.ends[0]?.to.place ?? null;

/** The place whose yes is missing on this computer, as in one set on another, or null. */
const askedOf = (cards: readonly MirrorCard[]): string | null =>
  cards.find((one) => one.may.includes("set"))?.ends[0]?.to.place ?? null;

/** The folder to begin with: the one whose yes is missing, or else the last one chosen. */
export const beginsIn = (
  places: readonly PlaceCard[],
  cards: readonly MirrorCard[],
): PlaceCard | null => {
  const asked = askedOf(cards);
  return asked === null ? targetOf(places) : (places.find((one) => one.place === asked) ?? null);
};
