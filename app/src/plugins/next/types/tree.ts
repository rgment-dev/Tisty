// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";

export interface TreeShowArgs extends Before.TreeShowArgs {
  /**
   * The id of the folder the rows go in, for a tree whose root is chosen, and only for one: a
   * folder the person has the plugin show, and that it may read.
   */
  readonly folder?: string;
}
