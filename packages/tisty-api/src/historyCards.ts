// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type { Answer, Body, FieldsRead, Outcome, Thing } from "./shapes";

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

/** How the two differ. */
export interface Compared {
  /** Whether what changed is longer than the lines told of it. */
  readonly cut: boolean;
  /** Whether how the lines end differs too, which no line shows. */
  readonly endings: boolean;
  /** Each run of lines, in order. */
  readonly items: readonly Difference[];
  /** What to send back as after for the part that follows, or null when this is the last. */
  readonly next: string | null;
  /** How many passwords or keys are covered in them. */
  readonly veiled: number;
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

/** Some lines one after another that changed the same way. */
export interface Difference {
  /** What became of them. */
  readonly change: LineChange;
  /** The number of the first one in what it is, from 1, or null when it is not there. */
  readonly now: number | null;
  /** The lines. */
  readonly text: string;
  /** The number of the first one in what it was, from 1, or null when it is not there. */
  readonly was: number | null;
}

/** Something written and not saved yet. */
export interface DraftCard {
  /** When it was last held, in UTC. */
  readonly at: string;
  /** Its name for the other calls. */
  readonly draft: string;
  /**
   * Names that text. A page that takes it sends this from then on; one that does not goes on with
   * the one it had.
   */
  readonly print: string;
  /** Whether what it was written over is still there. */
  readonly state: DraftState;
  /** What is written so far. Another page may have written part of it. */
  readonly text: string;
  /** Where it goes once it is saved. */
  readonly to: DraftFor;
  /** What Tisty does with it once its page closes. */
  readonly whenClosed: WhenClosed;
  /** Whether Tisty never puts it together with what somebody else wrote. */
  readonly whole: boolean;
}

/** Where a draft goes once it is saved. */
export type DraftFor =
  /** A document or an entry that is there. */
  | {
      /** The document, or the entry. */
      readonly of: Thing;
      readonly block?: never;
      readonly doc?: never;
      readonly kind?: never;
      readonly note?: never;
      readonly title?: never;
    }
  /** The block this window has open. Only that window is given it. */
  | {
      /** Which one. */
      readonly block: TheBlock;
      readonly of?: never;
      readonly doc?: never;
      readonly kind?: never;
      readonly note?: never;
      readonly title?: never;
    }
  /** An entry that is not there yet, in a document that is. */
  | {
      /**
       * The id of the document that takes it, as docs.addEntry takes it in place of kind. It goes
       * in no other: once that one is gone, it waits. Only one whose entries are notes takes it: a
       * section needs a heading, and a day its date.
       */
      readonly doc: string;
      readonly of?: never;
      readonly block?: never;
      readonly kind?: never;
      readonly note?: never;
      readonly title?: never;
    }
  /** An entry that is not there yet, in the document of a type. */
  | {
      /**
       * The type of document that takes it, as docs.addEntry takes it. Which one, when there are
       * several, Tisty says.
       */
      readonly kind: string;
      /** Whether it is a short note and not words, as docs.addEntry takes it. */
      readonly note?: boolean;
      /**
       * How to name the document that takes it, if there is none yet, as docs.addEntry takes it.
       */
      readonly title?: string;
      readonly of?: never;
      readonly block?: never;
      readonly doc?: never;
    };

/** Whether what a draft was written over is still there. */
export type DraftState =
  /** It is, and says the same. */
  | "same"
  /**
   * It is, and says something else by now. Saving puts both together, or waits if the draft is
   * whole.
   */
  | "changed"
  /** It is not there any more. */
  | "lost";

/** How many runs ended the same way. */
export interface EndShare {
  /** How they ended. */
  readonly ended: RunEnd;
  /** How many did. */
  readonly times: number;
}

/** When to keep a version. */
export type KeepWhen =
  /** Now, and no more. */
  | "now"
  /**
   * Each time the document changes, from now on. Not for a file: keep one now each time
   * places.changed tells of its folder.
   */
  | "always"
  /** No longer each time it changes. The versions already kept stay. */
  | "never";

/** What became of some lines. */
export type LineChange =
  /** They say the same. */
  | "same"
  /** They are only in what it is. */
  | "added"
  /** They are only in what it was. */
  | "removed";

/** One page of a list that can be read to its end. */
export interface ListOfDraftCard {
  /** What this page holds. */
  readonly items: readonly DraftCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfReviewCard {
  /** What this page holds. */
  readonly items: readonly ReviewCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfScriptCard {
  /** What this page holds. */
  readonly items: readonly ScriptCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfVersionCard {
  /** What this page holds. */
  readonly items: readonly VersionCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** Who did something. */
export interface MadeBy {
  /** Whose hand. */
  readonly kind: Maker;
  /** What the plugin or the agent is called, or null. */
  readonly name: string | null;
}

/** Whose hand did something. */
export type Maker =
  /** The person's. */
  | "person"
  /** A plugin's. */
  | "plugin"
  /** An agent's. */
  | "agent"
  /** It came from outside Tisty. */
  | "outside";

/** How a remark sounds. */
export type NoteTone =
  /** All is well. */
  | "good"
  /** Worth knowing. */
  | "plain"
  /** Worth a look. */
  | "warning";

/** How a script ended. */
export interface ProcessEnded {
  /**
   * Done when they said yes and it ran, however it ended; declined when they said no, which is no
   * error.
   */
  readonly answer: Answer;
  /**
   * The code it ended with, or null when it was cut, by its time or by the person, or did not run.
   */
  readonly code: number | null;
  /** What it wrote to its error output, up to 64 KB, or null when it did not run. */
  readonly error: Body | null;
  /** What it wrote to its standard output, when output asked for it, or null. */
  readonly output: ProcessOutput | null;
  /** Whether it was cut for running too long. */
  readonly timedOut: boolean;
  /** How long it ran, in milliseconds, or null when it did not. */
  readonly tookMs: number | null;
  /**
   * How many lines of what it wrote, to either, hold a password or a key Tisty knows. They come
   * covered. When that is not enough, all it wrote there comes empty and counts as one at least.
   * Tisty does not tell which.
   */
  readonly veiled: number;
}

/** What a script wrote to its standard output, read as UTF-8. */
export interface ProcessOutput {
  /**
   * Whether there was more than fits. Then it ends at a space or at the end of a line, never in the
   * middle of a word.
   */
  readonly cut: boolean;
  /**
   * The words, up to 1 MB, as they were written, but for the lines that come covered. Empty when a
   * password or a key Tisty knows could not be covered line by line.
   */
  readonly text: string;
}

/** One thing that waits for the person to decide. */
export interface ReviewCard {
  /** When it came, in UTC. For a clash, when the last of the two sides changed. */
  readonly at: string;
  /**
   * For a change, what it was proposed over, for history.compare to take: the document while it
   * still says that, or the version that said it. Null when that is not kept, when the plugin may
   * not read it, or for anything else.
   */
  readonly before: Thing | null;
  /** Who it comes from. */
  readonly by: MadeBy;
  /**
   * Which computer it was written on, or null when Tisty does not know, as for the file of a clash.
   */
  readonly computer: ReviewComputer | null;
  /**
   * What the document is or would be, as docs.list says it in kind. Null for one the plugin may not
   * read.
   */
  readonly docKind: string | null;
  /**
   * What docs.get would give as fields of the words that wait. Null when they have none, when it
   * was not asked for, when the plugin may not read those words, or when what waits is not a whole
   * document.
   */
  readonly fields: FieldsRead | null;
  /** What waits. */
  readonly kind: ReviewKind;
  /** Whether the plugin itself proposed it, so it may take it back. */
  readonly mine: boolean;
  /**
   * For a clash, the plugin's own mirror it waits in, by the name the plugin gave it. Null for the
   * others.
   */
  readonly mirror: string | null;
  /**
   * What the person should know before they decide, as that the document changed since. One line
   * each, in their language.
   */
  readonly notes: readonly string[];
  /** What it is about, or null when it is not there yet. */
  readonly of: Thing | null;
  /** For a clash, the place its file is in, by the name the plugin gave it. Null for the others. */
  readonly place: string | null;
  /** Names the words that wait, for reviews.open to show those very ones. */
  readonly print: string;
  /** Its name for the other calls. */
  readonly review: string;
  /** What it is, in the person's language. */
  readonly said: string;
  /**
   * What to look at with care in the words that wait: only what the change brings where before says
   * what there was, and otherwise all. In a document, what reaches the network or reads credentials
   * is looked for in its blocks of code alone. Empty when nothing was found, and null when Tisty
   * cannot tell the plugin, as when it may not read those words.
   */
  readonly signs: readonly ReviewSign[] | null;
  /** What it would be called, by the words that wait, or null when they give no title. */
  readonly title: string | null;
  /** Why, as who proposed it told the person, or null. */
  readonly why: string | null;
  /** What docs.get would give as wordsFields of the words that wait, or null. */
  readonly wordsFields: FieldsRead | null;
}

/** Which computer something was written on. */
export type ReviewComputer =
  /** The one the plugin runs on. */
  | "this"
  /** Another one of the person. */
  | "another";

/** What waits for the person. */
export type ReviewKind =
  /** Somebody proposes a change. */
  | "change"
  /** Somebody proposes something new. */
  | "new"
  /**
   * What is in Tisty and its file in a mirror of the plugin say something else, and the person
   * chooses.
   */
  | "clash";

/** What the window marks for the person to begin with. They decide. */
export type ReviewLeaning =
  /** Take what is proposed. */
  | "take"
  /** Leave it as it is in Tisty. */
  | "leave"
  /** Put both together. */
  | "merge";

/** How opening the window ended. */
export interface ReviewOpened {
  /** Done once it was opened, whatever they chose there. */
  readonly answer: Outcome;
  /**
   * The document made there, when it was a new one some plugin or agent proposed and this one may
   * read it.
   */
  readonly things: readonly Thing[];
}

/** How something the plugin proposed ended. */
export interface ReviewOutcome {
  /** Done when the person took it, declined when they left it, and waiting until they decide. */
  readonly answer: Outcome;
  /** The document made from it, when it proposed a new one and the plugin may read it. */
  readonly things: readonly Thing[];
}

/**
 * Something in the words that wait for the person to look at with care. It is no verdict, and a
 * word in a script may give one by mistake.
 */
export type ReviewSign =
  /** They hold a password or a key that Tisty knows as such. */
  | "secret"
  /** They run what they download. */
  | "fetched"
  /** Their code reaches the network. */
  | "network"
  /** Their code reads credentials. */
  | "credentials";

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

/** What a line answers while some conditions hold. */
export interface ScriptAnswer {
  /**
   * What it answers, by how the script ended. An end with no row hands on what the script wrote.
   * Left out, the script does not run at all.
   */
  readonly rows?: readonly ScriptRow[];
  /** What has to hold, all of it. Left out, it always does. */
  readonly when?: readonly ScriptWhen[];
}

/** A script to approve, with all that says how it runs. */
export interface ScriptAsked {
  /**
   * Its name, in lowercase letters, digits, dots, dashes and underscores, up to 64. It ends in
   * .ps1, .sh, .py or .js, and that says what runs it. One of Python names utf-8 as its encoding,
   * or none.
   */
  readonly name: string;
  /**
   * A file of a place the plugin may read, that holds the script: it needs what files.read needs
   * for it. Tisty reads it when it asks, the person is shown the file too, and the plugin is not
   * told what it holds. If the file changes later the approved one goes on running as it was, and
   * asking again brings in the change. One of the two is said, this or script.
   */
  readonly from?: Thing;
  /**
   * The variables that load code and that it still takes from its caller, as NODE_PATH or
   * PYTHONPATH. The person is told. Left out, none.
   */
  readonly keeps?: readonly string[];
  /**
   * The ways to call it. Left out, there is one, with no name, that hands on all as the script
   * writes it.
   */
  readonly lines?: readonly ScriptLine[];
  /**
   * What it hangs from: a document, one of its entries, a task or a folder the plugin may read. An
   * entry counts as its document. While that is in the trash the script does not run. Once it is
   * deleted for good, here or on another computer, the approval goes with it, as with
   * processes.drop. Tisty sees to it while it is open. Left out, it hangs from nothing.
   */
  readonly of?: Thing;
  /**
   * A folder the person gave for good, as places.list names it. Whatever it was given for, the
   * script may write there. One inside a Linux distribution of WSL has the script run in that
   * distribution, and needs platform.wsl. Once the person takes that folder back or gives another
   * under that name, the script stops, and runs again only with a new yes. With where as caller
   * only the distribution counts, so one that is in none is refused, nothing of this folder is used
   * and taking it back stops nothing.
   */
  readonly place?: string;
  /**
   * The script, whole. The person reads all of it before they say yes. Left out, it is the one from
   * says.
   */
  readonly script?: string;
  /** How long it may take, in seconds. Left out, a minute. */
  readonly seconds?: number;
  /**
   * In which programs it will be used and when, in a few words. The person reads them as yours,
   * since Tisty cannot check them. No part of what they approve: a change in these words alone asks
   * nothing. Left out, none are shown.
   */
  readonly used?: string;
  /** Where it works. Left out, in its place. */
  readonly where?: ScriptWhere;
}

/**
 * A line another program calls a script with. It stays the same for as long as the script is
 * approved.
 */
export interface ScriptCall {
  /** What to start it with, each as it goes. */
  readonly args: readonly string[];
  /** Its name, or null when the script has a single line with none. */
  readonly line: string | null;
  /** The program to start, which is Tisty's own on this computer. */
  readonly program: string;
  /** All of that written as one text, with its quotes. */
  readonly written: ScriptWritten;
}

/** A script and the lines it is called with. */
export interface ScriptCalls {
  /** Its lines, in the order they were sent. */
  readonly lines: readonly ScriptCall[];
  /** Its name. */
  readonly script: string;
}

/** A script the person approved. */
export interface ScriptCard {
  /** When the person approved it, or null when that cannot be read. */
  readonly at: string | null;
  /** The lines it is called with. */
  readonly lines: readonly ScriptCall[];
  /**
   * What it hangs from, or null when it hangs from nothing or from something the plugin may not
   * read now.
   */
  readonly of: Thing | null;
  /** Its place, as places.list names it, or null when it has none. */
  readonly place: string | null;
  /** Its name. */
  readonly script: string;
  /** How long it may take, in seconds, or null when that cannot be read. */
  readonly seconds: number | null;
  /** Whether a call would run it now. */
  readonly state: ScriptState;
  /** Where it works, or null when that cannot be read. */
  readonly where: ScriptWhere | null;
}

/** A way for a script to end that is no code of its own. */
export type ScriptEnd =
  /** It gave a code no other row names, or none at all. */
  | "any-other"
  /** It ran out of time, and was stopped with all it started. */
  | "late"
  /** It could not run. */
  | "not-run";

/** One of the ways to call a script. */
export interface ScriptLine {
  /** Its name, in lowercase letters, digits and dashes. */
  readonly line: string;
  /**
   * The field of what the caller sends in that says what the call is for, such as the name of a
   * tool. Of its value, the plain letters, the digits and _ - . : @ are kept with the run, up to
   * 64, for the person to know it by, and nothing else of what came. To look at it, the caller has
   * the same time and the same limits as for the conditions. Left out, nothing is kept.
   */
  readonly about?: string;
  /**
   * What it answers its caller. The first whose conditions hold is the one that counts. Left out,
   * all is handed on as the script writes it. When one does, nothing goes out until the script
   * ends, and of what it wrote, up to 1 MB of output and 64 KB of errors. For the ones that look at
   * a field, the caller has ten seconds to send in all it has, up to 16 MB, as JSON. When it is
   * something else or does not come whole, the script does not run and the caller is told with code
   * 1.
   */
  readonly answers?: readonly ScriptAnswer[];
  /**
   * The variables the script finds when it is called this way, named in capital letters, digits and
   * underscores. The ones known to say where code is loaded from are refused, and so are the ones
   * Tisty's own programs read, such as TISTY_DATA.
   */
  readonly vars?: Readonly<Record<string, string>>;
}

/**
 * Keeps an answer from coming again and again, as when a mail program calls for each message and is
 * to answer once in each conversation. It remembers what it said for a week. Kept back, the caller
 * is told nothing and all is well.
 */
export interface ScriptRepeat {
  /** The fields of what the caller sends in that tell one of its rounds from another. */
  readonly by: readonly string[];
  /** How often it may come. */
  readonly times: ScriptTimes;
  /**
   * The field where the caller itself says whether it had this answer just before, as one that
   * tries again may.
   */
  readonly told?: string;
}

/** What a line answers when its script ends one way. */
export interface ScriptRow {
  /** How it ended. No two rows of an answer say the same. */
  readonly on: number | ScriptEnd;
  /**
   * The code. Left out, the script's own. When it gave none: 1 if something else ended it, and 0 if
   * it ran out of time or could not run.
   */
  readonly code?: number;
  /** What goes to the errors. Left out, what the script wrote there. */
  readonly errors?: ScriptSays;
  /** What goes to the output. Left out, what the script wrote there. */
  readonly output?: ScriptSays;
  /** How often this may be answered. Left out, every time. */
  readonly repeat?: ScriptRepeat;
  /**
   * Whether this answer stops what the caller was about to do. The person reads it as yours, and it
   * is kept with the run. Left out, it does not.
   */
  readonly stops?: boolean;
}

/** Words a line writes in place of the script's own. */
export interface ScriptSays {
  /**
   * The words. Where they say {{errors}} go the script's own errors, and {{errors:json}} fits them
   * inside a JSON string: their first 2000 characters. Empty, nothing is written.
   */
  readonly text: string;
  /** What goes in that spot when the script wrote no errors. Left out, nothing. */
  readonly silent?: string;
  /**
   * Whether those errors go without the spaces and line ends around them. Left out, they go as they
   * are.
   */
  readonly trim?: boolean;
}

/** Whether a call to a script would run it now. */
export type ScriptState =
  /** It would. */
  | "ready"
  /** The person paused it. */
  | "paused"
  /** What it hangs from is in the trash. It runs again once that is back. */
  | "away"
  /** Its place is not there, leads somewhere else or was taken back. */
  | "place-missing"
  /** Its Linux distribution is no longer on this computer. */
  | "distro-missing"
  /** What Tisty keeps of it is not what the person approved. It takes a new yes. */
  | "changed"
  /** The program that ran it when the person approved it is not there now. It takes a new yes. */
  | "no-program"
  /** This version of Tisty cannot read what was approved. It can still be dropped. */
  | "unreadable";

/** How often one answer may come. */
export type ScriptTimes =
  /** Once in a round. When none of those fields comes, every time. */
  | "once"
  /** Never twice in a row. When none of those fields comes, never. */
  | "not-twice";

/** Something of the caller's that is there, or is not. */
export type ScriptWhen =
  /** A field at the top of the JSON it sends in. One that is null is not there. */
  | {
      /** Its name. */
      readonly field: string;
      /** Whether it has to be there, or to be missing. */
      readonly there: boolean;
      readonly var?: never;
    }
  /** A variable of its environment. */
  | {
      /** Whether it has to be there, or to be missing. */
      readonly there: boolean;
      /** Its name. */
      readonly var: string;
      readonly field?: never;
    };

/** Where a script works. */
export type ScriptWhere =
  /** In its place, or in an empty folder of Tisty's when it has none. */
  | "place"
  /** In the folder of whoever calls it, whichever that is. */
  | "caller";

/**
 * The same call as one text, for a program that keeps the line of a shell. Each gives the script's
 * own code.
 */
export interface ScriptWritten {
  /** For cmd, or null when Tisty is in a folder that no line of cmd can name. */
  readonly cmd: string | null;
  /** For PowerShell. */
  readonly powershell: string;
  /** For sh and those that read as it does. */
  readonly sh: string;
}

/** What the person approved. */
export interface ScriptsKept {
  /** How it ended. */
  readonly answer: Outcome;
  /** Each script with its lines. Empty when they said no. */
  readonly items: readonly ScriptCalls[];
}

/** The block a window of the plugin has open. */
export type TheBlock =
  /** The one of the window that asks. */
  "open";

/** What a thing says, in words. */
export interface ThingRead {
  /** What to send back as after for the part that follows, or null when this is the last. */
  readonly next: string | null;
  /** The thing. */
  readonly of: Thing;
  /** Names what it says, to send with a write. */
  readonly print: string;
  /** What it says, or this part of it. */
  readonly text: string;
  /** How many passwords or keys are covered in it. */
  readonly veiled: number;
}

/** One version. */
export interface VersionCard {
  /** When it was kept, in UTC. */
  readonly at: string;
  /**
   * Who wrote it, or null when Tisty does not know or something of it is covered. Always null for a
   * file.
   */
  readonly by: MadeBy | null;
  /** How many bytes it holds, with each password and key as short as its mark. */
  readonly bytes: number;
  /**
   * Whether it is the first one of a file, which stays however many come after. False for a
   * document.
   */
  readonly first: boolean;
  /** The name this plugin gave it, or null. Always null for a file. */
  readonly name: string | null;
  /** The document or the file with that version, to name it in the other calls. */
  readonly of: Thing;
}

/** What Tisty does by itself with what is held once its page closes. */
export type WhenClosed =
  /**
   * It is saved when it goes in cleanly, and kept when it does not. Of a block, without
   * blocks.write, it is as ask.
   */
  | "save"
  /** It is kept, and nobody is asked. */
  | "keep"
  /** It is kept, and the window of a block asks the person before it closes over it. */
  | "ask";
