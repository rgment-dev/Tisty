// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";

export interface CommandRunArgs extends Before.CommandRunArgs {
  /**
   * The folder it was run on, or the one that holds the document it was run on, as docs.listFolders
   * tells it now. It comes only when the plugin may read it.
   */
  readonly under?: FolderUnder;
}

/** What a folder is, for a command run on it or on what it holds. */
export interface FolderUnder {
  /** The name of its colour, or null. */
  readonly color: string | null;
  /** The name of its icon, or null. */
  readonly icon: string | null;
  /** The id of the folder. */
  readonly id: string;
  /** Its name, as the person sees it. */
  readonly name: string;
  /** The id of the folder it is in, or null: it is in none, or in one out of reach. */
  readonly parent: string | null;
  /** Whether the person has the plugin show this very folder. What is under it goes with it. */
  readonly shown: boolean;
}
