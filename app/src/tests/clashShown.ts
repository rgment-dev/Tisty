import type { ClashShown } from "../api/clashes";

export const shownClash = (more: Partial<ClashShown> = {}): ClashShown => ({
  review: "o-1",
  by: "Agents",
  title: "Style",
  place: "Rules",
  file: "all/style.md",
  why: "both",
  here: "print-of-tisty",
  there: "print-of-file",
  looked: {
    lines: [
      { side: "tisty", text: "words in tisty" },
      { side: "file", text: "words in the file" },
    ],
    onlyEndings: false,
    endings: false,
    long: null,
  },
  veiled: false,
  doc: { may: true, why: null },
  warns: [],
  outside: { may: true, why: null },
  ...more,
});
