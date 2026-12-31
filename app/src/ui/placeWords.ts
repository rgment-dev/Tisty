import { fill, t } from "../locales";
import type { PlaceKind, PlaceState, PlaceUse } from "../plugins/next/types";
import { plainToSee } from "./unseen";

const IN_A_FOLDER = {
  read: "pluginPlacesReadFolder",
  in: "pluginPlacesInFolder",
  out: "pluginPlacesOutFolder",
  obeyed: "pluginPlacesObeyed",
  runnable: "pluginPlacesRunnable",
} as const satisfies Record<PlaceUse, string>;

const IN_FILES = {
  read: "pluginPlacesReadFiles",
  in: "pluginPlacesInFiles",
  out: "pluginPlacesOutFiles",
  obeyed: "pluginPlacesObeyed",
  runnable: "pluginPlacesRunnable",
} as const satisfies Record<PlaceUse, string>;

export const placeUseSaid = (use: PlaceUse, kind: PlaceKind): string =>
  t((kind === "folder" ? IN_A_FOLDER : IN_FILES)[use]);

/** Which files come from a folder, or nothing when all do. */
export const placeEndingsSaid = (endings: readonly string[]): string | null =>
  endings.length === 0
    ? null
    : fill("pluginPlacesEndings", endings.map((one) => plainToSee(`.${one}`)).join(", "));

const GIVEN = {
  read: "pluginPlacedRead",
  in: "pluginPlacedIn",
  out: "pluginPlacedOut",
  obeyed: "pluginPlacedObeyed",
  runnable: "pluginPlacedRunnable",
} as const satisfies Record<PlaceUse, string>;

export const placeUsesGiven = (uses: readonly PlaceUse[]): string =>
  uses.map((one) => t(GIVEN[one])).join(" · ");

const STATES = {
  ready: null,
  missing: "pluginPlacedMissing",
  unset: "pluginPlacedUnset",
  "not-here": "pluginPlacedNotHere",
  barred: "pluginPlacedBarred",
  moved: "pluginPlacedMoved",
  stopped: "pluginPlacedStopped",
} as const satisfies Record<PlaceState, string | null>;

/** Why a place cannot be used as it is, or nothing when it can. */
export const placeStateSaid = (state: PlaceState): string | null => {
  const word = STATES[state];
  return word && t(word);
};
