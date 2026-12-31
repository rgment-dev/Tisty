import { PLUGIN_TALKS } from "../../featureFlags";
import { doorOf } from "../door/methods";
import type { Family } from "../kept/family";
import { DOORS } from "../kept/served";
import { fileDrawn } from "../pictured";
import { activity } from "./activity";
import { aside } from "./aside";
import { clock } from "./clock";
import { device } from "./device";
import { drafts } from "./drafts";
import { files } from "./files";
import { filing } from "./filing";
import { history } from "./history";
import { live } from "./live";
import { mirror } from "./mirror";
import { network } from "./network";
import { noticed } from "./noticed";
import { reviews } from "./reviews";
import { scripts } from "./scripts";
import { talks } from "./talks";
import { tending } from "./tending";
import { texts } from "./texts";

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
  texts,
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
export const textLinks = answered([texts]);
