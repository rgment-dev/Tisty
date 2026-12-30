import type { MirrorCard, MirrorMay, PlaceCard } from "tisty-api";

/** The folder to write in: the last one the person chose for it. */
export const targetOf = (places: readonly PlaceCard[]): PlaceCard | null =>
  places.findLast(({ kind, uses }) => kind === "folder" && uses.includes("out")) ?? null;

/** Whether something can be done now, as Tisty says of each file. */
export const may = (cards: readonly MirrorCard[], what: MirrorMay): boolean =>
  cards.some((one) => one.may.includes(what));

export const isPaused = (cards: readonly MirrorCard[]): boolean =>
  cards.length > 0 && cards.every(({ state }) => state === "paused");

/** A mirror with nothing in it yet is told in a card of its own, with no files. */
export const emptyOf = (cards: readonly MirrorCard[]): MirrorCard | undefined =>
  cards.find(({ ends }) => ends.length === 0);

/** What tells one from another in the list, and the name of its file. */
export const keyOf = ({ of, ends }: MirrorCard): string => JSON.stringify(of ?? ends[0]?.to);

export const fileOf = ({ ends }: MirrorCard): string => ends[0]?.to.file ?? "";
