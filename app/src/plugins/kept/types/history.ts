// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { MadeBy, Thing } from "./shared";

export interface HistoryCompareArgs {
  /** What it is, any of the same. */
  readonly now: Thing;
  /**
   * What it was: a document, a file of a place, a version of one, something proposed or loose
   * words.
   */
  readonly was: Thing;
  /** What next said, for the part that follows. */
  readonly after?: string;
}

export interface HistoryGetArgs {
  /** The document or the file, with the version. */
  readonly of: Thing;
  /** What next said, for the part that follows. */
  readonly after?: string;
}

export interface HistoryKeepArgs {
  /**
   * The document, or the file of a place, to keep a version of, or one of its versions to give it a
   * name.
   */
  readonly of: Thing;
  /** What to call it, for the person to find it later. Only for now. */
  readonly name?: string;
  /** When. Left out, now. */
  readonly when?: KeepWhen;
}

export interface HistoryListArgs {
  /** The document, or the file of a place, to list the versions of. */
  readonly of: Thing;
  /** What next said, for the page that follows. */
  readonly after?: string;
}

export interface HistoryRestoreArgs {
  /** The document or the file, with the version to go back to. */
  readonly of: Thing;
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
