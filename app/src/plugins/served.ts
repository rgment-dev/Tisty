import { PLUGIN_API_NEXT } from "../featureFlags";
import * as now from "./kept/api";
import * as next from "./kept/apiNext";

type Told = typeof next;

/** What this build serves: the minor that is out, or the next one when its flag is on. */
export const API_VERSION: string = PLUGIN_API_NEXT ? next.API_VERSION : now.API_VERSION;
export const NUMBERS: Told["NUMBERS"] = PLUGIN_API_NEXT
  ? next.NUMBERS
  : (now.NUMBERS as Told["NUMBERS"]);
export const LIMITS: Told["LIMITS"] = PLUGIN_API_NEXT ? next.LIMITS : now.LIMITS;
export const DOORS: Told["DOORS"] = PLUGIN_API_NEXT ? next.DOORS : {};
