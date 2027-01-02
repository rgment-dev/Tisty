import type { MirrorCard } from "tisty-api";

let made = 0;

/** A mirror as mirror.list gives it: a document kept in one file, both saying the same. */
export function mirror(doc: string, file: string, more: Partial<MirrorCard> = {}): MirrorCard {
  made += 1;
  return {
    mirror: `mirror-${made}`,
    of: { doc },
    way: "out",
    state: "in-step",
    said: "In step",
    ends: [
      {
        to: { place: "place-1", file },
        part: null,
        state: "in-step",
        said: "In step",
        why: "in-step",
        review: null,
        asks: null,
        changedAt: null,
        stopped: null,
        against: null,
        rivals: [],
      },
    ],
    may: ["run", "pause", "drop"],
    paused: [],
    review: null,
    ...more,
  };
}
