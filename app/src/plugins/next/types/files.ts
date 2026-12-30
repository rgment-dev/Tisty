// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { Outcome, Thing } from "./shared";

export interface FilesAddArgs {
  /** What it is called, with its ending. */
  readonly name: string;
  /** What it holds, in base64. Left out, from says it. */
  readonly bytes?: string;
  /** What it holds: loose words, or a file of a place. Left out, bytes says it. */
  readonly from?: Thing;
}

export interface FilesListArgs {
  /**
   * Where to look: a place or a folder in it, a document, a task, or a folder of Tisty for the
   * files of its documents. A single file gives its own card.
   */
  readonly of: Thing;
  /** What next said, for the page that follows. */
  readonly after?: string;
  /** Whether to look in the folders below too. Left out, it does. */
  readonly deep?: boolean;
  /** The endings to list, without the dot. Left out, any. */
  readonly endings?: readonly string[];
}

export interface FilesListAsideArgs {
  /** What next said, for the page that follows. */
  readonly after?: string;
}

export interface FilesPutBackArgs {
  /** What files.setAside or files.listAside gave. */
  readonly aside: string;
}

export interface FilesReadArgs {
  /** The form to give it in. */
  readonly form: FileForm;
  /** The file, as files.list names it. */
  readonly of: Thing;
  /** What next said, for the part that follows. */
  readonly after?: string;
}

export interface FilesSetAsideArgs {
  /** The file, in a place the person lets the plugin write in. */
  readonly of: Thing;
  /** Where the piece is looked for. */
  readonly part: AsidePart;
  /**
   * The whole piece as files.read gives it, with its passwords and keys covered. An item is told by
   * what it says, whatever its blanks.
   */
  readonly says: string;
}

/** A piece of a file that is set aside on this computer. */
export interface AsideCard {
  /** What files.putBack takes to give it back. */
  readonly aside: string;
  /** When it was set aside, in UTC. */
  readonly asideAt: string;
  /** When it was set aside, in the person's language. */
  readonly asideSaid: string;
  /** The file it came from. */
  readonly of: Thing;
  /** Where it was looked for. */
  readonly part: AsidePart;
  /**
   * What it says, with its passwords and keys covered, or null when the plugin may not read that
   * place.
   */
  readonly says: string | null;
}

/** Which piece of a file can be set aside. */
export type AsideKind =
  /** One line of a text. */
  | "line"
  /** One item of a list in a JSON file. */
  | "item";

/** Where the piece is looked for. */
export interface AsidePart {
  /** Where it is: the path of the list, with dots, or what the line starts with. */
  readonly at: string;
  /** Which piece. */
  readonly kind: AsideKind;
}

/** What came of keeping a file inside Tisty. */
export interface FileAdded {
  /** How it ended. */
  readonly answer: Outcome;
  /** The Markdown that shows it in a document, or null when it was not kept. */
  readonly cite: string | null;
  /** The file, to name it in the other calls. */
  readonly things: readonly Thing[];
}

/** One file. */
export interface FileCard {
  /** How many bytes it holds. */
  readonly bytes: number;
  /** When it last changed, in UTC, or null when nothing on this computer tells. */
  readonly changedAt: string | null;
  /** When it last changed, in the person's language, or null. */
  readonly changedSaid: string | null;
  /** Its type, as image/png. */
  readonly media: string;
  /** Its type in the person's language. */
  readonly mediaSaid: string;
  /** What it is called, with its ending. */
  readonly name: string;
  /** The file, to name it in the other calls. */
  readonly of: Thing;
  /** Its size in the person's language. */
  readonly sizeSaid: string;
}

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

/**
 * The form a file is given in. Tisty turns it into that form, so no plugin has to know the format.
 */
export type FileForm =
  /** Its words as they are. */
  | "text"
  /** Its bytes. */
  | "bytes"
  /** A small image of it. An SVG has none and is refused as unfit: it is read as text. */
  | "preview"
  /** Its words as Markdown, also from a docx and from HTML. */
  | "markdown"
  /** Its rows, from CSV and the like. */
  | "table"
  /** What a calendar holds, from an ics. */
  | "events"
  /**
   * Its values, from JSON, JSONL, TOML and XML: a tag of XML comes with its attributes and what is
   * inside.
   */
  | "data";

/** A file, read. */
export interface FileRead {
  /** What it holds. */
  readonly content: FileContent;
  /** What to send back as after for the part that follows, or null when this is the last. */
  readonly next: string | null;
  /** The file. */
  readonly of: Thing;
  /** Names what it holds, whichever the form. */
  readonly print: string;
  /** Whether Tisty could not look for passwords or keys in it, because it is no text. */
  readonly unchecked: boolean;
  /** How many passwords or keys are covered in it. */
  readonly veiled: number;
}

/** What came of setting a piece aside. */
export interface FileSetAside {
  /** How it ended. */
  readonly answer: Outcome;
  /**
   * What files.putBack takes to give it back, once done. Null otherwise: when it waits,
   * files.listAside gives it once the person says yes.
   */
  readonly aside: string | null;
  /** What reviews.open takes to show it, while it waits. Null otherwise. */
  readonly review: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfAsideCard {
  /** What this page holds. */
  readonly items: readonly AsideCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfFileCard {
  /** What this page holds. */
  readonly items: readonly FileCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}
