// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";
import type { TreeAdd, TreeNote } from "tisty-api";
import type { Filter } from "./shared";

export interface TreeShowArgs extends Omit<Before.TreeShowArgs, "rows"> {
  /**
   * The id of the folder the rows go in, for a tree whose root is chosen, and only for one: a
   * folder the person has the plugin show, and that it may read.
   */
  readonly folder?: string;
  /** The whole tree, every time: what the last call said and this one does not is gone. */
  readonly rows: readonly TreeRow[];
}

/** The few words at the right of each document of a row. */
export interface TreeNoteOf {
  /** The id of a note of the tree in the manifest. */
  readonly id: string;
  /**
   * The part or the field that says what goes where the note says {name}: there when it says it,
   * and only then. One that says nothing has no note.
   */
  readonly from?: string;
}

/**
 * A row of the sidebar, drawn by Tisty: a section, a folder, a group of documents under a name, a
 * document, or an action.
 */
export type TreeRow =
  | {
      /** The id of a section of the tree in the manifest, once in each place. */
      readonly id: string;
      readonly kind: "section";
      /** What it holds. */
      readonly rows: readonly TreeRow[];
      /** The + beside it. */
      readonly add?: TreeAdd;
      readonly name?: never;
      readonly note?: never;
      readonly icon?: never;
      readonly state?: never;
      readonly by?: never;
      readonly first?: never;
      readonly names?: never;
      readonly sort?: never;
      readonly where?: never;
    }
  | {
      /** The id of a folder under the root, once in the whole tree. */
      readonly id: string;
      readonly kind: "folder";
      /** What it holds. Whatever else is in it goes after, drawn as Tisty would. */
      readonly rows: readonly TreeRow[];
      readonly add?: never;
      readonly name?: never;
      readonly note?: never;
      readonly icon?: never;
      readonly state?: never;
      readonly by?: never;
      readonly first?: never;
      readonly names?: never;
      readonly sort?: never;
      readonly where?: never;
    }
  | {
      readonly kind: "group";
      /**
       * What the documents under it go by, on one line, such as a client, a month or an agent. Over
       * the files of one skill it folds, as a skill does.
       */
      readonly name: string;
      /** What goes under it. */
      readonly rows: readonly TreeRow[];
      /**
       * The few words at its right, over the files of one skill: without them, how many files it
       * has.
       */
      readonly note?: TreeNote;
      readonly add?: never;
      readonly id?: never;
      readonly icon?: never;
      readonly state?: never;
      readonly by?: never;
      readonly first?: never;
      readonly names?: never;
      readonly sort?: never;
      readonly where?: never;
    }
  | {
      /**
       * The id of a document under the root, once in the whole tree. Its name, its menu and what
       * opens it are Tisty's.
       */
      readonly id: string;
      readonly kind: "doc";
      /** One of the icons the manifest may name, in place of the one Tisty gives it. */
      readonly icon?: string;
      /** The few words at its right. */
      readonly note?: TreeNote;
      /**
       * The id of a state of the tree in the manifest. Once the document changes, Tisty shows it as
       * not confirmed until the tree is said again.
       */
      readonly state?: string;
      readonly add?: never;
      readonly rows?: never;
      readonly name?: never;
      readonly by?: never;
      readonly first?: never;
      readonly names?: never;
      readonly sort?: never;
      readonly where?: never;
    }
  /**
   * The documents that meet a filter, which Tisty looks for again each time one changes, also with
   * every page of the plugin closed. Up to 50 rows of a tree may ask.
   */
  | {
      readonly kind: "docs";
      /**
       * Which ones, among those of the folder that the plugin may read. A page of a document is no
       * row, so parent is refused. With head, the one it tells goes before the others of its group.
       */
      readonly where: Filter;
      /**
       * The parts or the fields that say what goes together, up to 3. They make one group and not
       * one inside another, called what the last one says. Left out, they go one after another. A
       * document that lacks one is in no group, and goes after the rows as any other. With head, a
       * group of one is only its document.
       */
      readonly by?: readonly string[];
      /** What goes first among what by says. The others go by their names. */
      readonly first?: readonly string[];
      /** One of the icons the manifest may name, in place of the one Tisty gives each. */
      readonly icon?: string;
      /** How to say what a part or a field says, by what it says. Left out, as it is said. */
      readonly names?: Readonly<Record<string, string>>;
      /** The few words at the right of each. */
      readonly note?: TreeNoteOf;
      /** How they go in their group. */
      readonly sort?: TreeSort;
      /**
       * The part or the field that says how each stands, with the id of a state of the tree in the
       * manifest. Any other word is none.
       */
      readonly state?: string;
      readonly add?: never;
      readonly id?: never;
      readonly rows?: never;
      readonly name?: never;
    }
  | {
      /**
       * The id of an action of the tree in the manifest. The row says its title and runs its
       * command. It shows only while the plugin has ui.commands.
       */
      readonly id: string;
      readonly kind: "action";
      /** The few words at its right. */
      readonly note?: TreeNote;
      /** The id of a state of the tree in the manifest. */
      readonly state?: string;
      readonly add?: never;
      readonly rows?: never;
      readonly name?: never;
      readonly icon?: never;
      readonly by?: never;
      readonly first?: never;
      readonly names?: never;
      readonly sort?: never;
      readonly where?: never;
    };

/** What documents go by, once they meet the filter of a row. */
export type TreeSort =
  /** As the person has them. */
  | "order"
  /** By their titles. */
  | "title"
  /** The last changed first. */
  | "changed"
  /** The last made first. */
  | "made";
