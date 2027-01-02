import { PLUGIN_TALKS } from "../../featureFlags";
import { activity } from "../calls/activity/activity";
import { fileDrawn } from "../calls/blocks/pictured";
import { clock } from "../calls/clock/clock";
import { device } from "../calls/device/device";
import { filing } from "../calls/documents/filing";
import { drafts } from "../calls/drafts/drafts";
import { aside } from "../calls/files/aside";
import { files } from "../calls/files/files";
import { history } from "../calls/history/history";
import { live } from "../calls/live/live";
import { noticed } from "../calls/live/noticed";
import { mirror } from "../calls/mirrors/mirror";
import { network } from "../calls/network/network";
import { reviews } from "../calls/reviews/reviews";
import { scripts } from "../calls/scripts/scripts";
import { talks } from "../calls/talks/talks";
import { tending } from "../calls/tasks/tending";
import { texts } from "../calls/texts/texts";
import { DOORS } from "../kept/api";
import type { Family } from "../kept/family";
import { doorOf } from "./methods";
import { openWithin } from "./opening";

const linksOfTexts = texts(openWithin);

const FAMILIES: readonly Family[] = [
  activity,
  aside,
  clock,
  device,
  drafts,
  files(fileDrawn),
  filing(doorOf),
  history,
  live,
  mirror,
  network,
  noticed,
  reviews,
  scripts,
  ...(PLUGIN_TALKS ? [talks] : []),
  tending,
  linksOfTexts,
];

// Of the first version too, and asked first where an assistant obeys the document.
const ASKED_SINCE: ReadonlySet<string> = new Set(["docs.append", "docs.create"]);

/** One that Tisty does not answer yet is not there for a plugin, whatever its family already says of it. */
const answered =
  (families: readonly Family[]): Family =>
  (...asked) =>
    Object.fromEntries(
      families
        .flatMap((one) => Object.entries(one(...asked)))
        .filter(([name]) => name in DOORS || ASKED_SINCE.has(name)),
    );

export const nextMethods = answered(FAMILIES);

/** What a card or a block may ask for of them: the links of what it drew. */
export const textLinks = answered([linksOfTexts]);
