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
   * The file as the plugin made it, in base64. Left out, text says it. A gif, a webp, a zip, an
   * epub and an xlsx only come so.
   */
  readonly bytes?: string;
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
   * or that it does not know.
   */
  | "zip"
  /** A book, in bytes, looked into as a zip. */
  | "epub"
  /**
   * A workbook, in bytes, looked into as a zip: with no macros and nothing brought from outside.
   */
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
