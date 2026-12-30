// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";

export interface DocsCreateFolderArgs {
  /** What it is called. */
  readonly name: string;
  /** The id of the folder it goes in. Left out, it is in none. */
  readonly folder?: string;
  /** One of the hues Tisty has for a folder. */
  readonly hue?: string;
  /** One of the icons Tisty draws for a folder. */
  readonly icon?: string;
}

export interface DocsMoveArgs {
  /** The ids of the documents, as docs.list gives them. */
  readonly ids: readonly string[];
  /** Whether to put them away in the archive, or take them out of it. Left out, neither. */
  readonly archived?: boolean;
  /**
   * The id of the document they go right before, in the order the person sees. Left out, they keep
   * their order.
   */
  readonly before?: string;
  /** The id of the folder they go in, or null for none. Left out, they stay where they are. */
  readonly folder?: string | null;
}

export interface DocsSetFieldsArgs {
  /** The documents and what changes in each. All of them change, or none. */
  readonly items: readonly FieldsOf[];
  /** Whether only to tell if it can be done, with nothing written. */
  readonly try?: boolean;
}

export interface DocRead extends Before.DocRead {
  /**
   * What the header of the document says, by the name of each field, as docs.setFields takes it. It
   * is empty when there is no header, and null when Tisty cannot read it.
   */
  readonly fields: FieldsRead | null;
  /**
   * What the header its words begin with says, under that of the document, or null when they begin
   * with none Tisty reads.
   */
  readonly wordsFields: FieldsRead | null;
}

/** What changes in one document. */
export interface FieldsOf {
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
  /** The tags to put on it, without #. */
  readonly addTags?: readonly string[];
  /** What each field is to say, by its name, or null to take it out. Those left out stay. */
  readonly fields?: Readonly<Record<string, string | number | boolean | readonly string[] | null>>;
  /** Which header the fields are in. Left out, that of the document. */
  readonly header?: Header;
  /**
   * The print docs.get or the last write gave: it changes only while it still names what the
   * document says. Left out, whatever it says now.
   */
  readonly print?: string;
  /** The tags to take off it, without #. One written in its words is not taken off. */
  readonly removeTags?: readonly string[];
}

/** What a header says, by the name of each field, as docs.setFields takes it. */
export type FieldsRead = Readonly<Record<string, string | number | boolean | readonly string[]>>;

export interface FolderCard extends Before.FolderCard {
  /** Whether the person has the plugin show this very folder. What is under it goes with it. */
  readonly shown: boolean;
}

/** Which header of a document. */
export type Header =
  /** The one of the document, which is made when it has none. */
  | "document"
  /** The one its words begin with, under that of the document. It is never made. */
  | "words";
