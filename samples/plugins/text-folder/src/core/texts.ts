import type { MirrorCard } from "tisty-api";

export interface Texts {
  /** How many documents came. */
  readonly count: number;
  /** What Tisty says of the mirror while nothing came or it waits for the person, or null. */
  readonly said: string | null;
  /** The folder the person has yet to choose on this computer, or null. */
  readonly lost: string | null;
  /** The folder whose yes is missing on this computer, as in one set on another, or null. */
  readonly asked: string | null;
}

/** What the cards of a mirror say all together, or null when there is no mirror. */
export function textsOf(cards: readonly MirrorCard[]): Texts | null {
  const [first] = cards;
  if (!first) return null;
  // A file on its way has a card too, with no document yet.
  const count = cards.filter(({ of }) => of !== null).length;
  const lost = cards.find(({ may }) => may.includes("place"));
  const asked = cards.find(({ may }) => may.includes("set"));
  return {
    count,
    said: count === 0 ? first.said : (asked?.said ?? null),
    lost: lost?.ends[0]?.to.place ?? null,
    asked: asked?.ends[0]?.to.place ?? null,
  };
}
