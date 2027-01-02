import type { ClashShown, YesShown } from "../api/clashes";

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

export const shownYes = (more: Partial<YesShown> = {}): YesShown => ({
  review: "o-1",
  by: "Agents",
  title: "Style",
  asks: "out",
  files: [{ place: "Rules", file: "all/style.md" }],
  whys: ["first"],
  runs: [],
  scripts: [],
  marks: [],
  print: "print-of-it-all",
  looked: {
    lines: [{ side: "file", text: "words that go out" }],
    onlyEndings: false,
    endings: false,
    long: null,
  },
  veiled: false,
  new: true,
  becomes: null,
  leaves: null,
  same: false,
  yes: { may: true, why: null },
  after: true,
  ...more,
});
