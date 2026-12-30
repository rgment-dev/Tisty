// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { MadeBy, Thing } from "./shared";

export interface ActivityGetArgs {
  /**
   * What to tell the activity of, fifty at most: documents, tasks and scripts of the plugin's own.
   */
  readonly of: readonly Thing[];
  /**
   * From when, in the person's own time: a day, all of it, or a day and a time. Left out, thirty
   * days back.
   */
  readonly from?: string;
  /**
   * Until when: a day, all of it, or a day and a time, and what came at that very time is left out.
   * Left out, now.
   */
  readonly to?: string;
}

/** What happened to each thing. */
export interface Activities {
  /** One for each thing asked for, in the same order. */
  readonly items: readonly ActivityItem[];
}

/** What happened to one thing. */
export interface Activity {
  /**
   * Each day asked for, one with nothing too. The first and the last hold only what came within the
   * time asked for.
   */
  readonly days: readonly ActivityDay[];
  /** The latest things that happened, the last first. */
  readonly latest: readonly Deed[];
  /**
   * What Tisty remarks of its runs since then, whatever days were asked for. Facts are in the rest.
   */
  readonly notes: readonly ActivityNote[];
  /** Which agents are at it now. Only of a task. */
  readonly now: readonly MadeBy[];
  /**
   * What that score is made of. They come before the score does, and empty when Tisty weighs
   * nothing of it.
   */
  readonly parts: readonly ScorePart[];
  /**
   * From 1 to 5 how well it has gone since it last changed, whatever days were asked for, or null
   * when it is too soon to tell or Tisty weighs nothing of it.
   */
  readonly score: number | null;
  /**
   * Since when its runs and its reads are counted, in UTC: thirty days at most, never before it was
   * there or the plugin could read it, nor before the person set the count back. Null when neither
   * is known.
   */
  readonly since: string | null;
  /**
   * The names of the programs that may use it with Tisty seeing nothing of it. While there is one,
   * no use counted is not proof of no use.
   */
  readonly unseen: readonly string[];
  /**
   * How well each version that ran went, the latest first. Empty while a single one ran or the
   * plugin may not read its history.
   */
  readonly versions: readonly VersionScore[];
}

/** What happened in one day. */
export interface ActivityDay {
  /**
   * How many times it changed, or null when that is not known: the day has not come, or it was not
   * there yet or out of reach of the plugin.
   */
  readonly changes: number | null;
  /** The day. */
  readonly day: string;
  /** How many of those did not end well. Null when runs is. */
  readonly failed: number | null;
  /**
   * How many times it was read to be put to use, or null when that is not known: Tisty does not see
   * who reads a thing like it, the person does not let it look, its text is not here yet, or the
   * day is before since. Zero is that Tisty looked and nobody did.
   */
  readonly reads: number | null;
  /**
   * How many times it was called to run, also while the person had it off, or null when that is not
   * known: it is not something that runs, its text is not here yet, or the day is before since.
   * Zero is that nothing called it.
   */
  readonly runs: number | null;
  /** How many words it had at the end of the day, or null when that is not known. */
  readonly words: number | null;
}

/** What happened to one of the things asked for. */
export interface ActivityItem {
  /**
   * What happened to it, or null when it is not there or the plugin may not know of it. The two are
   * never told apart.
   */
  readonly activity: Activity | null;
  /** The thing, as it was asked for. */
  readonly of: Thing;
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
  /** How it ended, when it was run, or null. */
  readonly ended: RunEnd | null;
  /** What was done. */
  readonly kind: DeedKind;
  /** How long it took, in milliseconds, when it was run, or null. */
  readonly tookMs: number | null;
  /**
   * The version it left, as history.list names it, or null when it is not kept or the plugin may
   * not read its history.
   */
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

/** How a run ended. */
export type RunEnd =
  /** It ran to its end. The code says what it answered. */
  | "ran"
  /** It broke while it ran. */
  | "failed"
  /** It ran out of time. */
  | "timed-out"
  /** What called it did not wait for its end. */
  | "cut"
  /** It could not start. */
  | "not-started"
  /** The person has not allowed it there. */
  | "not-allowed"
  /** It is no longer what the person allowed. */
  | "changed"
  /** The person had it off. */
  | "off";

/** One of the parts the score is made of. */
export interface ScorePart {
  /** What could make it better, in the person's language, or null when there is nothing to do. */
  readonly advice: string | null;
  /** What was seen, in the person's language. */
  readonly said: string;
  /**
   * From 1 to 5 how well this part goes, or null when it is too soon to tell or there is nothing to
   * tell it by.
   */
  readonly score: number | null;
}

/** How well one of its versions went. */
export interface VersionScore {
  /** From 1 to 5, or null when it ran too little to tell. */
  readonly score: number | null;
  /** The version, as history.list names it, or what it says now by the name it would have there. */
  readonly version: string;
}
