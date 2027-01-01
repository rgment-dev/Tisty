import type { MirrorOf } from "../api/pluginMirrors";
import { fill, t } from "../locales";
import type { FilePart } from "../plugins/kept/types";
import { plainToSee } from "./unseen";

export const MIRROR_WAYS = {
  out: "pluginMirrorOut",
  in: "pluginMirrorIn",
  both: "pluginMirrorBoth",
} as const;

const PARTS = {
  key: "pluginMirrorPartKey",
  line: "pluginMirrorPartLine",
  section: "pluginMirrorPartSection",
  item: "pluginMirrorPartItem",
} as const;

export const partSaid = ({ kind, at }: FilePart) => fill(PARTS[kind], plainToSee(at));

const MADE = /^[0-7][0-9a-hjkmnp-tv-z]{25}$/i;

/** What its plugin calls a place nobody chose here, unless Tisty made the name up. */
export const placeCalled = (place: string): string | null =>
  MADE.test(place) ? null : plainToSee(place);

/** Whether it says each thing it takes, and not what they meet. */
export const namesEach = ({ titles, own }: MirrorOf) => titles.length + own.length > 0;

export const ownSaid = ({ own }: MirrorOf) =>
  own.length > 0 && fill("pluginMirrorOwn", listed(own));

const listed = (all: readonly string[]) => all.map(plainToSee).join(", ");

export const titled = (title: string | null) => (title ? plainToSee(title) : t("untitledDoc"));

// Every limit is said, or the person would take it for more than it is.
export function mirrorLimits(of: MirrorOf): string[] {
  const all: string[] = [];
  if (of.folder) all.push(fill("pluginMirrorFolder", titled(of.folder.title)));
  if (of.under) all.push(fill("pluginMirrorUnder", titled(of.under.title)));
  if (of.kinds.length > 0) all.push(fill("pluginMirrorKinds", listed(of.kinds)));
  if (of.tags.length > 0) all.push(fill("pluginMirrorTags", listed(of.tags)));
  for (const [name, says] of Object.entries(of.fields))
    all.push(fill("pluginMirrorField", plainToSee(name), listed([says].flat())));
  if (of.madeHere) all.push(t("pluginMirrorMadeHere"));
  if (of.computers) all.push(t("pluginMirrorComputers"));
  return all;
}
