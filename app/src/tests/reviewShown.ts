import type { ReviewShown } from "../api/reviews";

export const leaves = (
  over: Partial<NonNullable<ReviewShown["leaves"]>> = {},
): NonNullable<ReviewShown["leaves"]> => ({
  text: "print-of-after",
  over: "print-of-now",
  uneven: false,
  looked: {
    lines: [
      { side: "tisty", text: "words of now" },
      { side: "file", text: "words proposed" },
    ],
    onlyEndings: false,
    endings: false,
    long: null,
  },
  ...over,
});

export const shownReview = (over: Partial<ReviewShown> = {}): ReviewShown => ({
  review: "p-1",
  by: "acme",
  from: { id: "acme", provenance: "listed" },
  title: "Minutes",
  folder: null,
  new: false,
  why: null,
  at: "2026-11-19T10:42:00Z",
  print: "print-of-proposed",
  stands: "takes",
  torn: [],
  leaves: leaves(),
  shut: null,
  veiled: false,
  runs: false,
  ...over,
});
