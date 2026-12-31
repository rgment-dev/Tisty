// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { MadeBy, Maker, Thing } from "./shared";

export interface ActivityGetArgs {
  /**
   * What to tell the activity of, fifty at most: documents, tasks and scripts of the plugin's own.
   * As many things as asked for times as many days cannot be over 1550, which is fifty for the
   * thirty days it goes back by itself and today.
   */
  readonly of: readonly Thing[];
  /**
   * From when to count its runs, its score, its parts, its notes and its versions, instead of from
   * when the person set the count back: a day, all of it, or a day and a time, in the person's own
   * time. The days told are still those of from and to. One before what may be known counts as what
   * may be known, and one still to come counts as now. Left out, what the person set.
   */
  readonly countFrom?: string;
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
  /** What it was called for, the same way. */
  readonly about: readonly ActivityShare[];
  /**
   * Each day asked for, one with nothing too. The first and the last hold only what came within the
   * time asked for.
   */
  readonly days: readonly ActivityDay[];
  /** How many runs of the time asked for ended each way. */
  readonly ends: readonly EndShare[];
  /**
   * The latest things that happened in the time asked for, the last first: fifty at most, or twenty
   * when more than twenty things were asked for.
   */
  readonly latest: readonly Deed[];
  /**
   * What Tisty remarks of it, whatever days were asked for: how its runs go, what is worth a look
   * in its text, and what is left before it has a score. Facts are in the rest.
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
   * Where it ran, the same way: the name of each Linux distro, and null for this computer itself.
   * Empty without platform.wsl.
   */
  readonly places: readonly ActivityShare[];
  /**
   * From 1 to 5 how well it has gone since it last changed, whatever days were asked for, or null
   * when it is too soon to tell or Tisty weighs nothing of it.
   */
  readonly score: number | null;
  /**
   * Since when its runs and its reads are counted, in UTC: thirty days at most, never before it was
   * there or the plugin could read it, nor before the day after something out of reach last had its
   * name, nor, for its runs, before countFrom, or before the person set the count back when neither
   * that nor from was sent. Null when neither is known.
   */
  readonly since: string | null;
  /**
   * How long the slow ones take, in milliseconds: nine in ten take that at most. Reckoned the same
   * way, or null with fewer than ten timed.
   */
  readonly slowMs: number | null;
  /** The runs that took longest in the time asked for, five at most. */
  readonly slowest: readonly Deed[];
  /**
   * How long half of its runs take at most, in milliseconds, or null with fewer than five timed. It
   * looks at the runs of the time asked for, of the version that ran last in it, and the latest
   * weigh the most.
   */
  readonly typicalMs: number | null;
  /**
   * The names of the programs that may use it with Tisty seeing nothing of it. While there is one,
   * no use counted is not proof of no use.
   */
  readonly unseen: readonly string[];
  /**
   * How each version that ran went, the latest first, ten at most. Empty when the plugin may not
   * read its history.
   */
  readonly versions: readonly RunVersion[];
  /** Who ran it or read it in the time asked for, whoever did it most first, ten at most. */
  readonly who: readonly ActivityShare[];
}

/** What happened in one day. */
export interface ActivityDay {
  /**
   * How many times it changed, or null when that is not known: the day has not come, it was not
   * there yet or was out of reach of the plugin, or it is a script. What was written in the journal
   * of a task counts only for who holds tasks.journal.
   */
  readonly changes: number | null;
  /** The day. */
  readonly day: string;
  /**
   * How many of those did not end well: every end but ran, not-allowed and off, and for a script a
   * code other than zero too, unless its author wrote what to answer to that code or Tisty did not
   * note whether they had. Null when runs is.
   */
  readonly failed: number | null;
  /**
   * How many times it was read to be put to use, or null when that is not known: Tisty does not see
   * who reads a thing like it, the person does not let it look, its text is not here yet, the day
   * is before since, or something out of reach has its name, or may have had it that day, since
   * reads are kept by name. Reads under a name count from the day after it was given that name, and
   * that day is null. Each /name the person wrote counts, even when what ran was something else
   * with that name. Zero is that Tisty looked and nobody did.
   */
  readonly reads: number | null;
  /**
   * How many times it was called to run, also while the person had it off, or null when that is not
   * known: it is not something that runs, its text is not here yet, the day is before since, or
   * something out of reach has its name, or may have had it that day. Calls are kept by name, and
   * are told of the first that has it. Zero is that nothing called it.
   */
  readonly runs: number | null;
  /**
   * How many of those stopped what called it, or null when runs is or none of them says it. A run
   * of a script says it only when it gave an answer its author wrote, which tells whether it stops
   * the caller.
   */
  readonly stopped: number | null;
  /** How long all of them took, in milliseconds, or null when runs is. */
  readonly tookMs: number | null;
  /**
   * How many words it had at the end of the day, or null when that is not known: it was not there
   * yet or was out of reach of the plugin, its text of then is not kept, or it is not a document.
   */
  readonly words: number | null;
}

/** What happened to one of the things asked for. */
export interface ActivityItem {
  /**
   * What happened to it, or null when it is not there or the plugin may not know of it, also for
   * want of the permission to read things like it. They are never told apart. The call is refused
   * for what is lacking only when it is lacking for everything asked for.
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

/** What its runs or its reads that have something in common add up to. */
export interface ActivityShare {
  /** What kind of hand it was, in who, or null in the other lists. */
  readonly kind: Maker | null;
  /** What they have in common, or null when nothing said it. */
  readonly name: string | null;
  /**
   * How many of them stopped what called it, or null when they are reads or none of them says it.
   */
  readonly stopped: number | null;
  /** How many there were. */
  readonly times: number;
  /** How long they took in all, in milliseconds. */
  readonly tookMs: number;
}

/** One thing that happened. */
export interface Deed {
  /**
   * What it was called for, by the name the caller gives it, when it was run and that was said, or
   * null.
   */
  readonly about: string | null;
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
  /**
   * Whether it stopped what called it, when it was run, or null when nothing says it. A run of a
   * script says it only when it gave an answer its author wrote.
   */
  readonly stopped: boolean | null;
  /** How long it took, in milliseconds, when it was run, or null. */
  readonly tookMs: number | null;
  /**
   * The version it left, as history.list names it, or null when it is not kept, something of it is
   * covered or the plugin may not read its history.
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

/** How many runs ended the same way. */
export interface EndShare {
  /** How they ended. */
  readonly ended: RunEnd;
  /** How many did. */
  readonly times: number;
}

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
  /** What it is written for is not on this computer. */
  | "no-interpreter"
  /** The Linux distro it runs in could not be read. */
  | "no-distro"
  /** It is not set up on this computer. */
  | "not-set-up"
  /** The person has not allowed it there. */
  | "not-allowed"
  /** It is no longer what the person allowed. */
  | "changed"
  /** The person had it off. */
  | "off";

/** How one of its versions went. */
export interface RunVersion {
  /** How many times it ran since then. */
  readonly runs: number;
  /**
   * From 1 to 5, that of the latest text that ran enough where several read the same once covered,
   * or null when it ran too little to tell.
   */
  readonly score: number | null;
  /**
   * When it first ran, in UTC, since countFrom or else since the person set the count back if they
   * did, whatever days were asked for.
   */
  readonly since: string;
  /** The version, as history.list names it, or what it says now by the name it would have there. */
  readonly version: string;
}

/** One of the parts the score is made of. */
export interface ScorePart {
  /** What could make it better, in the person's language, or null when there is nothing to do. */
  readonly advice: string | null;
  /** What it looks at, in the person's language. */
  readonly name: string;
  /** What was seen, in the person's language. */
  readonly said: string;
  /**
   * From 1 to 5 how well this part goes, or null when it is too soon to tell or there is nothing to
   * tell it by.
   */
  readonly score: number | null;
}
