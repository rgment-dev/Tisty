import type { MirrorCard } from "tisty-api";

export interface Texts {
  /** How many documents came. */
  readonly count: number;
  /** What Tisty says of the mirror while nothing came, or null. */
  readonly said: string | null;
  /** The folder the person has yet to choose on this computer, or null. */
  readonly lost: string | null;
}

/** What the cards of a mirror say all together, or null when there is no mirror. */
export function textsOf(cards: readonly MirrorCard[]): Texts | null {
  const [first] = cards;
  if (!first) return null;
  // A file on its way has a card too, with no document yet.
  const count = cards.filter(({ of }) => of !== null).length;
  const lost = cards.find(({ may }) => may.includes("place"));
  return {
    count,
    said: count === 0 ? first.said : null,
    lost: lost?.ends[0]?.to.place ?? null,
  };
}
