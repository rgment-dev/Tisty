import { MEASURES, measureFor, measureNow } from "./breadth";
import type { Filed } from "./core";
import { t } from "./locales";
import type { Place } from "./places";
import { carriedNow } from "./plugins/calls/blocks/carried";
import type { Choice } from "./ui/Menu";

export const MEASURE_WORDS = {
  narrow: "measureNarrow",
  normal: "measureNormal",
  wide: "measureWide",
  full: "measureFull",
} as const;

// An agent's file has its card, and what a plugin draws its own page: only the text of a plain document widens.
export const widens = (place: Place): boolean => place !== "agents" && !carriedNow(place);

export const measureChoice = (doc: Filed): Choice => {
  const now = measureNow(doc.id);
  return {
    key: "measure",
    icon: "↔",
    label: t("measure"),
    into: {
      label: t("measure"),
      choices: MEASURES.map((one) => ({
        key: one,
        label: t(MEASURE_WORDS[one]),
        on: one === now,
        onPick: () => measureFor(doc.id, one),
      })),
    },
  };
};
