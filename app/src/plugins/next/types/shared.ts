// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";
import type { Owner, Priority, TaskStatus } from "tisty-api";
import type { SheetChangedArgs } from "./sheet";

export interface Hello extends Omit<Before.Hello, "sheet"> {
  /**
   * That the view stands beside what the person has open, under a bar of Tisty's own with its title
   * and the button that closes it. Only there.
   */
  readonly beside?: true;
  /** The document a sheet shows. Only in a sheet. */
  readonly sheet?: SheetChangedArgs;
}

/** Some days in a row. With neither end, any day. */
export interface DaySpan {
  /** The first one. */
  readonly from?: string;
  /** The last one, that day too. */
  readonly to?: string;
}

/** Which tasks: those that meet all of what it says. An empty list asks for nothing. */
export interface TaskFilter {
  /** The day it is for. One with no day is left out. */
  readonly day?: DaySpan;
  /** The day it is due by. One with no deadline is left out. */
  readonly deadline?: DaySpan;
  /** The ids of some lists, for the tasks in any of them. */
  readonly lists?: readonly string[];
  /** Whose it is. */
  readonly owner?: Owner;
  /** The id of a task, for its parts. */
  readonly partOf?: string;
  /** Any of these priorities. */
  readonly priorities?: readonly Priority[];
  /** Whether they are still to do or done. */
  readonly status?: TaskStatus;
  /** The tags it wears, all of them, without #. */
  readonly tags?: readonly string[];
}

/** How a header says whose computer its document is for. */
export interface ComputerMark {
  /** How it says it, with {computer} where it names the computer, as on-{computer}. */
  readonly as: string;
  /** The field that says it. */
  readonly field: string;
}

/** Whose computer a folder is for. */
export type ComputerOf =
  /** This one. */
  | "this"
  /** None in particular. */
  | "everyone";

/** What a file holds, in the form that was asked for. */
export type FileContent =
  /** Its words as they are. */
  | {
      readonly form: "text";
      /** The words. */
      readonly text: string;
      readonly bytes?: never;
      readonly height?: never;
      readonly media?: never;
      readonly width?: never;
      readonly rows?: never;
      readonly items?: never;
      readonly value?: never;
    }
  /** Its bytes. */
  | {
      /** The bytes, in base64. */
      readonly bytes: string;
      readonly form: "bytes";
      readonly text?: never;
      readonly height?: never;
      readonly media?: never;
      readonly width?: never;
      readonly rows?: never;
      readonly items?: never;
      readonly value?: never;
    }
  /** A small image of it. */
  | {
      /** The image, in base64. */
      readonly bytes: string;
      readonly form: "preview";
      /** How tall it is, in pixels. */
      readonly height: number;
      /** Its type, as image/png. */
      readonly media: string;
      /** How wide it is, in pixels: 640 at most, as its height. */
      readonly width: number;
      readonly text?: never;
      readonly rows?: never;
      readonly items?: never;
      readonly value?: never;
    }
  /** Its words as Markdown. */
  | {
      readonly form: "markdown";
      /** The Markdown. */
      readonly text: string;
      readonly bytes?: never;
      readonly height?: never;
      readonly media?: never;
      readonly width?: never;
      readonly rows?: never;
      readonly items?: never;
      readonly value?: never;
    }
  /** Its rows. */
  | {
      readonly form: "table";
      /** Each row, with the words of each cell. The first one names them when the file does. */
      readonly rows: readonly (readonly string[])[];
      readonly text?: never;
      readonly bytes?: never;
      readonly height?: never;
      readonly media?: never;
      readonly width?: never;
      readonly items?: never;
      readonly value?: never;
    }
  /** What a calendar holds. */
  | {
      readonly form: "events";
      /**
       * Each event. One that repeats comes once for each day it falls on, from a year ago to a year
       * from now, and one whose repeat Tisty does not follow comes on its first day alone.
       */
      readonly items: readonly FileEvent[];
      readonly text?: never;
      readonly bytes?: never;
      readonly height?: never;
      readonly media?: never;
      readonly width?: never;
      readonly rows?: never;
      readonly value?: never;
    }
  /** Its values. */
  | {
      readonly form: "data";
      /** The value, as JSON would write it. */
      readonly value: unknown;
      readonly text?: never;
      readonly bytes?: never;
      readonly height?: never;
      readonly media?: never;
      readonly width?: never;
      readonly rows?: never;
      readonly items?: never;
    };

/** One event of a calendar. */
export interface FileEvent {
  /** The last day it takes, or the hour it ends, told the same way, or null. */
  readonly endsAt: string | null;
  /** What the calendar calls it, the same each time it is read. */
  readonly id: string;
  /** Where it is, or null. */
  readonly location: string | null;
  /** When it starts, as 2026-12-21 for a whole day or 2026-12-21T09:30 in the person's own time. */
  readonly startsAt: string;
  /** What else it says, or null. */
  readonly text: string | null;
  /** What it is. */
  readonly title: string;
}

/** Which documents: those that meet all of what it says. */
export interface Filter {
  /**
   * What else a field may say, by its name, beside what fields asks of it: words or patterns, up to
   * 20, or none. A document where it says anything else is held, neither in nor out, as a later
   * version may write what this one does not know. So is one where it says two things that fit what
   * fields or marked ask of it.
   */
  readonly beside?: Readonly<Record<string, readonly string[]>>;
  /** Whose computer its folder is for, any of these. Left out, any computer. */
  readonly computers?: readonly ComputerOf[];
  /**
   * What its fields say, each the very same words or words with named parts, as {who}/notes/{name}.
   * A part takes no /, and only the last one, as {name...}, takes the rest. Several are any of
   * them, with the same parts.
   */
  readonly fields?: Readonly<Record<string, string | readonly string[]>>;
  /** The id of a folder, for what is in it and in those below it. */
  readonly folder?: string;
  /**
   * The fields that tell which document goes before the others of its group. It leaves none out.
   */
  readonly head?: Readonly<Record<string, string | readonly string[]>>;
  /** Any of these types, as docs.get tells each in kind. */
  readonly kinds?: readonly string[];
  /** Whether only those first kept in Tisty on this computer, wherever they are now. */
  readonly madeHere?: boolean;
  /**
   * What in its header also says whose computer it is for. One that has that field goes only where
   * its folder says the same computer, or none when the field names none. One without it goes as
   * its folder. It counts only with computers.
   */
  readonly marked?: ComputerMark;
  /** The id of a document, for its pages. */
  readonly parent?: string;
  /** The tags it wears, all of them, without #. */
  readonly tags?: readonly string[];
}

/** A path from where it starts, with /. It goes neither up nor elsewhere. */
export type Inside = string;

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

/** How opening something of Tisty's ended. Never what the person saw there. */
export interface Opened {
  /** How it ended. */
  readonly answer: Outcome;
}

/** How a write or a question to the person ended. None of them is an error. */
export type Outcome =
  /** It is done. */
  | "done"
  /** It is kept, and nothing changes until the person decides. reviews.list tells it. */
  | "waiting"
  /** The person said no. */
  | "declined";

/** A file of a place outside Tisty. */
export interface PlacedFile {
  /** The file, by its path from the place, with /. */
  readonly file: Inside;
  /** The place, as places.list names it. Never where it is. */
  readonly place: string;
}

/** How a write ended. */
export interface Settled {
  /** How it ended. */
  readonly answer: Outcome;
  /**
   * Names what the one thing it wrote said once it was written, to send with the next write. Null
   * when there is none, or several.
   */
  readonly print: string | null;
  /** What reviews.open takes to show it, while it waits. Null otherwise. */
  readonly review: string | null;
  /** What it made or changed, once done. Empty otherwise. */
  readonly things: readonly Thing[];
}

/**
 * One thing of the person's or of the plugin's. A call that takes any of several kinds of thing
 * takes them this way, and says which; one that takes a single kind asks for its id alone. Naming
 * one gives no right over it: a call never hands over what the plugin could not read by itself.
 */
export type Thing =
  /** A document, or one entry of it. */
  | {
      /** The id of the document, as docs.list gives it. */
      readonly doc: string;
      /** One of its entries, as docs.listEntries names it. */
      readonly entry?: string;
      /** It as it was then, by the name history.list gives that version. */
      readonly version?: string;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly mirror?: never;
      readonly of?: never;
      readonly to?: never;
      readonly text?: never;
    }
  /** A task. */
  | {
      /** The id of the task, as tasks.list gives it. */
      readonly task: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly mirror?: never;
      readonly of?: never;
      readonly to?: never;
      readonly text?: never;
    }
  /** A folder of Tisty. */
  | {
      /** The id of the folder, as docs.listFolders gives it. */
      readonly folder: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly task?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly mirror?: never;
      readonly of?: never;
      readonly to?: never;
      readonly text?: never;
    }
  /** A place outside Tisty the person chose, or a file or a folder in it. */
  | {
      /** The place, as places.list names it. Never where it is. */
      readonly place: string;
      /**
       * The file or the folder in it, by its path from the place, with /. Left out, the place
       * itself.
       */
      readonly file?: Inside;
      /** It as it was then, by the name history.list gives that version. */
      readonly version?: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly mirror?: never;
      readonly of?: never;
      readonly to?: never;
      readonly text?: never;
    }
  /** A file kept inside Tisty. */
  | {
      /** The file, as files.list names it. */
      readonly attached: Inside;
      /** It as it was then, by the name history.list gives that version. */
      readonly version?: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly mirror?: never;
      readonly of?: never;
      readonly to?: never;
      readonly text?: never;
    }
  /** What the plugin keeps for itself. */
  | {
      /** Its key, as store.set took it. */
      readonly own: string;
      /** It as it was then, by the name history.list gives that version. */
      readonly version?: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly mirror?: never;
      readonly of?: never;
      readonly to?: never;
      readonly text?: never;
    }
  /** A conversation with an agent. */
  | {
      /** The conversation, by its id. */
      readonly talk: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly review?: never;
      readonly script?: never;
      readonly mirror?: never;
      readonly of?: never;
      readonly to?: never;
      readonly text?: never;
    }
  /** What waits for the person to decide: what is proposed. */
  | {
      /** Which one, as reviews.list names it. */
      readonly review: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly script?: never;
      readonly mirror?: never;
      readonly of?: never;
      readonly to?: never;
      readonly text?: never;
    }
  /** A script of the plugin's own that the person approved. */
  | {
      /** Its name, as processes.keep took it. */
      readonly script: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly mirror?: never;
      readonly of?: never;
      readonly to?: never;
      readonly text?: never;
    }
  /** What a mirror would write in one of its files. Only to be read. */
  | {
      /** The mirror, by its name. */
      readonly mirror: string;
      /** What it would write there: a document, a task or own data. */
      readonly of: Thing;
      /** The file. */
      readonly to: PlacedFile;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly text?: never;
    }
  /** Loose words, which are nowhere yet. */
  | {
      /** The words. */
      readonly text: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly mirror?: never;
      readonly of?: never;
      readonly to?: never;
    };
