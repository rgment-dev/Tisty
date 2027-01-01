// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type { Filter } from "./shapes";

/** How a proposal of a block ended. */
export type BlockAnswer =
  /** The person said yes and it was written. */
  | "done"
  /** The person said no. */
  | "declined"
  /** The person said yes and it could not be written. Tisty told them why. */
  | "failed";

/** A block, as its document says it. */
export interface BlockSaid {
  /** The language its fence is written in. */
  readonly language: string;
  /** What the fence says. */
  readonly source: string;
  /**
   * Only in the block's own window: whether the plugin writes nothing here by itself, as in a page
   * of an agent's document. Then block.update is refused, and block.propose shows the change to the
   * person.
   */
  readonly asks?: boolean | null;
  /**
   * Only on a page of a document: whether the block has a window of its own that can be opened from
   * here.
   */
  readonly opens?: boolean | null;
}

/** What a card points at. */
export type CardThing =
  /** One place of a document of Agents, by the path agents.get tells it in. */
  | "agent-place"
  /** What is in a place outside Tisty the person chose for the plugin. */
  | "place";

/** How a command that opened a menu ended. */
export interface CommandDone {
  /**
   * Whether the keys go back to the button that opened the menu. Tisty reads it only in the window
   * of a block, for a button of its bar that opens one.
   */
  readonly back?: boolean | null;
}

/** A block as a drawing, for where no page runs. */
export interface Drawing {
  /**
   * One SVG that says its size in a viewBox or in pixels, with nothing it needs from outside. The
   * root's own style is dropped.
   */
  readonly svg: string;
  /**
   * The room its block leaves above it in the document, in pixels, so the picture stands where the
   * block draws it. Paper and the web leave none.
   */
  readonly above?: number | null;
  /**
   * How wide it is in the letters of the page around it, as CSS counts an em, so its words match
   * the page's on paper and on the web. One that says it may run over several sheets.
   */
  readonly letters?: number | null;
  /**
   * Whether it is read at once, as a chart is: a web page then fits it to a narrower room, and
   * scrolls across any other.
   */
  readonly whole?: boolean | null;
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

/** The colors a folder or a list can wear, each as CSS writes it. */
export interface Hues {
  readonly amber: string;
  readonly blue: string;
  readonly brown: string;
  /** One no folder nor list can be given, and any plugin may draw with, since 1.1. */
  readonly coral: string;
  readonly gray: string;
  readonly green: string;
  readonly indigo: string;
  readonly orange: string;
  readonly pink: string;
  readonly purple: string;
  readonly red: string;
  readonly teal: string;
}

/** What changes of one of the plugin's own entries. What is left out stays as it was. */
export interface ItemChange {
  /** Its id in the manifest; for a row, the kind of its sheet. */
  readonly id: string;
  /**
   * view for its entry in the sidebar, bar for its option in a menu or its button in a block's
   * window, row for the entry a type of document has in the sidebar.
   */
  readonly kind: ItemKind;
  /**
   * Whether the option is marked as on. Only for a bar. Words with no command show only while they
   * are.
   */
  readonly active?: boolean;
  /** The number beside it, up to 9,999. 0 or null shows none. */
  readonly count?: number | null;
  /**
   * What the number says, on one line, for who rests the pointer on it or hears the entry read: 3
   * ideas wait to be sorted. Only for a view or a row, and only while it shows a number. null takes
   * it away.
   */
  readonly countLabel?: string | null;
  /**
   * Whether the option stays in its place and only says the reason the manifest gives. Only for a
   * bar that declares a reason.
   */
  readonly disabled?: boolean;
  /** Whether it is out of sight. The person can hide it too, and theirs wins. */
  readonly hidden?: boolean;
}

/**
 * Where the plugin declares it: contributes.views, contributes.bars or the row of
 * contributes.sheets.
 */
export type ItemKind = "view" | "bar" | "row";

/** What Tisty opens. */
export type OpenKind =
  /** A task. */
  | "task"
  /** A document. */
  | "doc"
  /** What carries a tag. */
  | "tag"
  /** A file, in the program that opens it on this computer. */
  | "file"
  /**
   * The earlier versions of a document the plugin reads, beside the document. They open once for a
   * click or a key in the frame that asks, within a second, or once for a command the person ran
   * while it runs.
   */
  | "history"
  /**
   * The plugin's own window where the person sets it up, and never another plugin's. It opens once
   * for a click or a key in the frame that asks, within a second, or once for a command they ran
   * while it runs; otherwise nothing opens.
   */
  | "settings"
  /**
   * The page of the folder the plugin keeps, at one of the ids its manifest declares in opens when
   * one is said. Nothing opens while another plugin shows that folder.
   */
  | "page"
  /**
   * One of the plugin's own views, and never another plugin's. It opens once for a click or a key
   * in the frame that asks, within a second, or once for a command the person ran while it runs;
   * otherwise nothing opens.
   */
  | "view";

/** The kinds of file a plugin may save: none that a system runs. */
export type SaveKind =
  /** An image: painted from an SVG, or as it is in bytes. */
  | "png"
  /** An image on white: painted from an SVG, or as it is in bytes. */
  | "jpg"
  /** A drawing, without what it could run or fetch. */
  | "svg"
  /** A table, with its columns apart by commas. */
  | "csv"
  /** Words alone. */
  | "txt"
  /** Words in Markdown. */
  | "md"
  /** An image, in bytes. */
  | "gif"
  /** An image, in bytes. */
  | "webp"
  /** Data, well formed. */
  | "json"
  /** A calendar. */
  | "ics"
  /** An outline, as the readers of feeds share. */
  | "opml"
  /**
   * A page. One that runs anything or brings anything from outside is refused: its images and fonts
   * go inside it. A link the person follows stays, and a form sends nothing.
   */
  | "html"
  /**
   * Several files, in bytes. Tisty looks into each one, and refuses it whole for one that could run
   * or that it does not know, an svg or another zip among them. A page in it is as one alone: each
   * carries its own style and images inside it, and shows no other file of the zip.
   */
  | "zip"
  /** A workbook, which Tisty writes from a table. */
  | "xlsx";

/** A page of the settings of Tisty. */
export type SettingsSection =
  /** What Tisty writes for the agents of this computer, and in whose folders. */
  | "agents"
  /** How Tisty looks, and its language. Since 1.1. */
  | "window"
  /** When and how Tisty tells the person of something. Since 1.1. */
  | "notices"
  /** How documents are written and signed. Since 1.1. */
  | "writing"
  /** What Tisty keeps on this computer, and how much it weighs. Since 1.1. */
  | "storage";

/**
 * What is saved, as sheets of cells: up to 100,000 of them and 500 different formats, counting
 * every sheet.
 */
export interface Table {
  /** In order: at least one, and up to 50. */
  readonly sheets: readonly TableSheet[];
}

/** Where the content of a cell stands. */
export type TableAlign = "start" | "center" | "end";

/** A cell with more than its value. */
export interface TableCell {
  /**
   * A day, as 2026-12-30, or a time of one, as 2026-12-30T18:30, from March 1900. It takes the
   * place of value, and is shown as the computer writes them.
   */
  readonly date?: string;
  /** How it looks. */
  readonly format?: TableFormat;
  /**
   * Where the cell leads when the person follows it: http, https or mailto, with no name of a user.
   * Tisty says the address over it, and in it when there is no value or it is blank.
   */
  readonly link?: string;
  /** Words, a number, or yes or no. Words are always words, whatever they begin with. */
  readonly value?: string | number | boolean;
}

/** How a column looks. */
export interface TableColumn {
  /** How wide it is, in figures of the letter of the table. Left out, as wide as any. */
  readonly width?: number;
}

/** What a number counts. */
export type TableCounts =
  /** Nothing but itself. */
  | "plain"
  /** Parts of a whole. A half is written 50 %. */
  | "percent"
  /** Money, with the letters of which. */
  | "money";

/** How a cell looks. */
export interface TableFormat {
  /** Where it stands. Left out, words at the start and numbers at the end. */
  readonly align?: TableAlign;
  /** Behind them, as #1a2b3c. */
  readonly background?: string;
  /** In bold. */
  readonly bold?: boolean;
  /** A thin line all around. */
  readonly border?: boolean;
  /** Of the words, as #1a2b3c. */
  readonly color?: string;
  /** In italics. */
  readonly italic?: boolean;
  /** How a number is written. A date has its own way and takes none. */
  readonly number?: TableNumber;
  /** Whether it goes on in another line when it does not fit, and shows the lines it has. */
  readonly wrap?: boolean;
}

/** The first rows and columns of a sheet, which stay in sight. */
export interface TableFrozen {
  /** How many columns. */
  readonly columns?: number;
  /** How many rows. */
  readonly rows?: number;
}

/** Several cells shown as one. */
export interface TableMerged {
  /** The first column, counted from 0. */
  readonly column: number;
  /** How many columns. */
  readonly columns: number;
  /** The first row, counted from 0. */
  readonly row: number;
  /** How many rows. */
  readonly rows: number;
}

/** How a number is written. */
export interface TableNumber {
  /** What it counts. */
  readonly as: TableCounts;
  /** The three letters of the money, as EUR. Only with money, which needs it. */
  readonly currency?: string;
  /**
   * How many figures after the point. Left out, those a plain number has, none in a percent and two
   * in money.
   */
  readonly decimals?: number;
  /** Whether the thousands are set apart. Money always sets them apart. */
  readonly grouped?: boolean;
}

/** One sheet of a table. */
export interface TableSheet {
  /**
   * What its tab says: up to 31 characters, none of []:*?/\ and no apostrophe at an end. No two
   * sheets of a table have the same, whatever the case.
   */
  readonly name: string;
  /** From the top, each with its cells from the first column. A null leaves a cell empty. */
  readonly rows: readonly (readonly (string | number | boolean | null | TableCell)[])[];
  /** How the columns look, from the first. */
  readonly columns?: readonly TableColumn[];
  /** What stays in sight as the rest moves. */
  readonly frozen?: TableFrozen;
  /**
   * Cells shown as one, with what the first says. They do not cross, and the others say nothing.
   */
  readonly merged?: readonly TableMerged[];
}

/** The colors Tisty wears now, each as CSS writes it. */
export interface Theme {
  /** What can be pressed, and what is chosen. */
  readonly accent: string;
  /** Behind what is chosen. */
  readonly "accent-soft": string;
  /** Behind what is pressed. */
  readonly active: string;
  /** Behind everything. */
  readonly bg: string;
  /** Behind the sheet of a document. */
  readonly desk: string;
  /** Words that are barely there. */
  readonly faint: string;
  /** The thinnest line. */
  readonly hair: string;
  /** Behind what the pointer is over. */
  readonly hover: string;
  /** The words. */
  readonly ink: string;
  /** A line between two things. */
  readonly line: string;
  /** A panel that floats over the page. */
  readonly panel: string;
  /** The bar at the side. */
  readonly rail: string;
  /** The sheet of a document. */
  readonly sheet: string;
  /** Words that matter less. */
  readonly soft: string;
}

/** The + of a section, which runs one of the plugin's commands. */
export interface TreeAdd {
  /** The id of an action of the tree in the manifest. */
  readonly action: string;
  /** What the menu of the + offers, each value once. With one, the + takes it with no menu. */
  readonly choices?: readonly TreeChoice[];
}

/** One of the options the + of a section offers. */
export interface TreeChoice {
  /** What the person reads. */
  readonly name: string;
  /** What the command gets as choice. */
  readonly value: string;
}

/** The few words at the right of a document. */
export interface TreeNote {
  /** The id of a note of the tree in the manifest. */
  readonly id: string;
  /** What goes where the note says {name}: there when it says it, and only then. */
  readonly name?: string;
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
       * What it gathers, in the plugin's own words, on one line. Over the files kept with one
       * document it folds.
       */
      readonly name: string;
      /** What goes under it. */
      readonly rows: readonly TreeRow[];
      /**
       * The few words at its right, over the files kept with one document: without them, how many
       * there are.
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
