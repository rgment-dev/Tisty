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
