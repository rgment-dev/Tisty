// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";

export interface Lacking extends Before.Lacking {
  /**
   * Whether the person lets AI assistants in Tisty: never which ones, nor how they are set. Null
   * when the plugin may not know, as it holds none of docs.read, docs.private, activity.read,
   * agents.read and talks.open.
   */
  readonly assistants: boolean | null;
}
