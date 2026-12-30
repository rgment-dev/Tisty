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
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
  /** The tags to put on it, without #. */
  readonly addTags?: readonly string[];
  /** What each field is to say, by its name, or null to take it out. Those left out stay. */
  readonly fields?: Readonly<Record<string, string | number | boolean | readonly string[] | null>>;
  /** The tags to take off it, without #. */
  readonly removeTags?: readonly string[];
}

export interface FolderCard extends Before.FolderCard {
  /** Whether the person has the plugin show this very folder. What is under it goes with it. */
  readonly shown: boolean;
}
