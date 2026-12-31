// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";

export interface CardCopyPathArgs extends Omit<Before.CardCopyPathArgs, "kind"> {
  /**
   * With the kind place, and only with it: the place, as places.list names it. Then path is the
   * file or the folder in it, by its path from the place, with /, or a dot for the place itself.
   * The plugin has to be allowed to read there, or to bring in from there: one that may not is told
   * the same as when nothing is there.
   */
  readonly place?: string;
  /** What the path is of. */
  readonly kind: CardThing;
}

export interface CardOpenMenuArgs extends Omit<Before.CardOpenMenuArgs, "kind"> {
  /**
   * With the kind place, and only with it: the place, as places.list names it. Then path is the
   * file or the folder in it, by its path from the place, with /, or a dot for the place itself.
   * The plugin has to be allowed to read there, or to bring in from there: one that may not is told
   * the same as when nothing is there.
   */
  readonly place?: string;
  /** What the menu is of. */
  readonly kind: CardThing;
}

/** What a card points at. */
export type CardThing =
  /** One place of a document of Agents, by the path agents.get tells it in. */
  | "agent-place"
  /** What is in a place outside Tisty the person chose for the plugin. */
  | "place";
