import { PLUGIN_TALKS } from "../../featureFlags";
import { DOORS } from "../served";
import { activity } from "./activity";
import { clock } from "./clock";
import { device } from "./device";
import { drafts } from "./drafts";
import { earlier } from "./earlier";
import type { Family } from "./family";
import { files } from "./files";
import { filing } from "./filing";
import { history } from "./history";
import { live } from "./live";
import { mirror } from "./mirror";
import { network } from "./network";
import { reviews } from "./reviews";
import { scripts } from "./scripts";
import { talks } from "./talks";
import { tending } from "./tending";

const FAMILIES: readonly Family[] = [
  activity,
  clock,
  device,
  drafts,
  files,
  filing,
  history,
  live,
  mirror,
  network,
  reviews,
  earlier,
  scripts,
  ...(PLUGIN_TALKS ? [talks] : []),
  tending,
];

/** One that Tisty does not answer yet is not there for a plugin, whatever its family already says of it. */
export const nextMethods: Family = (...asked) =>
  Object.fromEntries(
    FAMILIES.flatMap((one) => Object.entries(one(...asked))).filter(([name]) => name in DOORS),
  );
