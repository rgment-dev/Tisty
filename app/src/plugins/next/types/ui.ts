// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";

export interface UiOpenArgs extends Omit<Before.UiOpenArgs, "kind" | "section"> {
  /**
   * Whether the view stands beside what the person has open instead of in its place. It stays while
   * they go from one thing to another, and view.changed tells it which. One at a time: another
   * takes its place, and the person closes it. Only for a view, and for a plugin that asks for 1.1
   * in api.
   */
  readonly beside?: boolean;
  /** What to open. */
  readonly kind: OpenKind;
  /**
   * A page of the settings of Tisty instead of the plugin's own window. Only for settings, and
   * under the same rule of the click.
   */
  readonly section?: SettingsSection;
}

export interface UiSaveArgs extends Omit<Before.UiSaveArgs, "kind" | "text"> {
  /**
   * The file as the plugin made it, in base64. Left out, text says it. A gif, a webp and a zip only
   * come so.
   */
  readonly bytes?: string;
  /**
   * What the file says, as sheets of cells, for Tisty to write. An xlsx only comes so, and nothing
   * else does.
   */
  readonly table?: Table;
  /**
   * What the file says. For a png, a jpg or an svg, one SVG that says its size. Left out, bytes
   * says it.
   */
  readonly text?: string;
  /** What kind of file it is, which is also its ending. */
  readonly kind: SaveKind;
}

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
