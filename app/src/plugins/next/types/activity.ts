// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { MadeBy, Thing } from "./shared";

export interface ActivityGetArgs {
  /**
   * What to tell the activity of: a document, a task, a folder, a file, a conversation or own data.
   */
  readonly of: Thing;
  /** The first day, that day too. Left out, thirty days back. */
  readonly from?: string;
  /** The last day, that day too. Left out, today. */
  readonly to?: string;
}

/** What happened to one thing. */
export interface Activity {
  /** Each day asked for, one with nothing too. */
  readonly days: readonly ActivityDay[];
  /** The latest things that happened, the last first. */
  readonly latest: readonly Deed[];
  /** What Tisty remarks of it. Facts are in the rest. */
  readonly notes: readonly ActivityNote[];
  /** Who is at it now. */
  readonly now: readonly MadeBy[];
  /** The thing. */
  readonly of: Thing;
  /** From 1 to 5 how well it goes, or null when Tisty has nothing to say. */
  readonly score: number | null;
}

/** What happened in one day. */
export interface ActivityDay {
  /** How many times it changed. */
  readonly changes: number;
  /** The day. */
  readonly day: string;
  /** How many of those failed. */
  readonly failed: number;
  /**
   * How many times it was read by an agent. Zero while the person does not let Tisty look at that.
   */
  readonly reads: number;
  /** How many times it was run. */
  readonly runs: number;
  /** How many words it had at the end of the day, or null when it has none to count. */
  readonly words: number | null;
}

/** A remark of Tisty's. */
export interface ActivityNote {
  /** The words, in the person's language. */
  readonly said: string;
  /** How it sounds. */
  readonly tone: NoteTone;
}

/** One thing that happened. */
export interface Deed {
  /** When, in UTC. */
  readonly at: string;
  /** Who did it. */
  readonly by: MadeBy;
  /** The code it ended with, when it was run, or null. */
  readonly code: number | null;
  /** What was done. */
  readonly kind: DeedKind;
  /** How long it took, in milliseconds, when it was run, or null. */
  readonly tookMs: number | null;
  /** The version it left, as history.list names it, or null. */
  readonly version: string | null;
}

/** What somebody did to it. */
export type DeedKind =
  /** Changed it. */
  | "changed"
  /** Read it. */
  | "read"
  /** Ran it. */
  | "ran";

/** How a remark sounds. */
export type NoteTone =
  /** All is well. */
  | "good"
  /** Worth knowing. */
  | "plain"
  /** Worth a look. */
  | "warning";
