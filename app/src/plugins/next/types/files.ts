// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { FileContent, Outcome, Thing } from "./shared";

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

export interface FilesReadArgs {
  /** The form to give it in. */
  readonly form: FileForm;
  /** The file, as files.list names it. */
  readonly of: Thing;
  /** What next said, for the part that follows. */
  readonly after?: string;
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
