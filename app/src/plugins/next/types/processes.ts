// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { Outcome, Thing } from "./shared";

export interface ProcessesDropArgs {
  /** The script, by its name. */
  readonly script: string;
}

export interface ProcessesDropEarlierArgs {
  /**
   * Which ones, as processes.listEarlier names them. The person says yes to all of them at once,
   * and to no other.
   */
  readonly scripts: readonly string[];
  /**
   * Whether something else is already in the place of each. Then only the approval goes, and one a
   * program still calls stays. Left out, Tisty also takes out of the files of those programs what
   * calls them, and on this computer it puts back there what the person had before.
   */
  readonly replaced?: boolean;
}

export interface ProcessesKeepArgs {
  /** The scripts, in one question for all of them. All are approved, or none. */
  readonly scripts: readonly ScriptAsked[];
}

export interface ProcessesListArgs {
  /** One script, by its name. Left out, all the plugin has approved. */
  readonly script?: string;
}

export type ProcessesListEarlierArgs = Record<string, never>;

/** How a request to take back earlier scripts ended. */
export interface EarlierDropped {
  /** How it ended. It is done when the person said yes, though one of them may have stayed. */
  readonly answer: Outcome;
  /** Each one, in the order they were named. None when the person said no. */
  readonly items: readonly EarlierEnd[];
}

/** How one of them ended. */
export interface EarlierEnd {
  /**
   * Whether its approval is gone. When it is not, it goes on running as before: a program calls it
   * still, it changed meanwhile, or a file could not be read or written.
   */
  readonly dropped: boolean;
  /** Which one, as it was named. */
  readonly earlier: string;
}

/**
 * A script the person approved in a Tisty before 1.1, when only Tisty put them where other programs
 * call them. Which plugin asked for it was not kept.
 */
export interface EarlierScript {
  /**
   * The Linux distribution of WSL it runs in, by its name, or null when it runs on this computer.
   */
  readonly distro: string | null;
  /**
   * What processes.dropEarlier names it by. Two of the same name, one in a Linux distribution, have
   * each their own.
   */
  readonly earlier: string;
  /** The programs it was approved for, as the person knows them. */
  readonly programs: readonly string[];
  /** Its name. */
  readonly script: string;
  /** How long it may take, in seconds, or null when that cannot be read. */
  readonly seconds: number | null;
  /** Whether a call would run it now. */
  readonly state: ScriptState;
}

/** One page of a list that can be read to its end. */
export interface ListOfEarlierScript {
  /** What this page holds. */
  readonly items: readonly EarlierScript[];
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
  /** Its name. It ends in .ps1, .sh, .py or .js, and that says what runs it. */
  readonly name: string;
  /** The script, whole. The person reads all of it before they say yes. */
  readonly script: string;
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
   * only the distribution counts, so nothing of this folder is used and taking it back stops
   * nothing.
   */
  readonly place?: string;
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
   * The variables the script finds when it is called this way. The ones known to say where code is
   * loaded from are refused.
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
