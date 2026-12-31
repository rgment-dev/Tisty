import type { MirrorCard, MirrorMay, PlaceCard } from "tisty-api";

/** The folder the conversations come from: the last one the person chose for it. */
export const sourceOf = (places: readonly PlaceCard[]): PlaceCard | null =>
  places.findLast(({ kind, uses }) => kind === "folder" && uses.includes("in")) ?? null;

export const may = (cards: readonly MirrorCard[], what: MirrorMay): boolean =>
  cards.some((one) => one.may.includes(what));

/** A mirror with nothing in it yet is told in a card of its own, with no files. */
export const emptyOf = (cards: readonly MirrorCard[]): MirrorCard | undefined =>
  cards.find(({ of, ends }) => of === null && ends.length === 0);

/** The name of its file, or null when the plugin may not read documents: it could say what is in one. */
export const fileOf = ({ ends }: MirrorCard): string | null => ends[0]?.to.file ?? null;

/** The name of the file, without its folders or its ending. */
export const titleOf = (card: MirrorCard): string =>
  (fileOf(card)?.split("/").at(-1) ?? "").replace(/\.jsonl$/, "");

/** The document a conversation is in, or null while it is only a file. */
export const docOf = ({ of }: MirrorCard): string | null =>
  of !== null && "doc" in of ? (of.doc ?? null) : null;

/** The place the person has yet to choose on this computer, or null. */
export const lostOf = (cards: readonly MirrorCard[]): string | null =>
  cards.find((one) => one.may.includes("place"))?.ends[0]?.to.place ?? null;
