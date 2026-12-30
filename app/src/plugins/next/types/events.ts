// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";

export interface EventsChangedArgs extends Omit<Before.EventsChangedArgs, "kind"> {
  /** What kind of thing changed. */
  readonly kind: EventKind;
}

/** What a plugin may hear of. */
export type EventKind =
  /** Tasks, their steps, notes and records, and the lists. */
  | "tasks"
  /** Documents and folders. */
  | "docs"
  /** What links what. */
  | "links"
  /**
   * A round of the sync brought something, or the person let AI assistants in Tisty or shut them
   * out, as doorOpen tells in agents.check.
   */
  | "sync"
  /** What mirror.list answers the plugin. Since 1.1. */
  | "mirrors"
  /** What reviews.list answers the plugin. Since 1.1. */
  | "reviews";
