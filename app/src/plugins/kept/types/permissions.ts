// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";

export interface PermissionsAskArgs extends Before.PermissionsAskArgs {
  /**
   * Which of them, when the manifest asks for the same permission more than once, as the manifest
   * narrows it: one type alone is { "kind": "helpers/recipe" }, and one it does not narrow is {}.
   * Left out, any of them is enough.
   */
  readonly reach?: Narrowed;
}

export interface PermissionsCheckArgs extends Before.PermissionsCheckArgs {
  /**
   * Which of them, when the manifest asks for the same permission more than once, as the manifest
   * narrows it: one type alone is { "kind": "helpers/recipe" }, and one it does not narrow is {}.
   * Left out, any of them is enough.
   */
  readonly reach?: Narrowed;
}

export interface Lacking extends Before.Lacking {
  /**
   * Whether the person lets AI assistants in Tisty: never which ones, nor how they are set. Null
   * when the plugin may not know, as it holds none of docs.read, docs.private, activity.read,
   * agents.read and talks.open.
   */
  readonly assistants: boolean | null;
}

/**
 * One of the permissions a manifest may ask for more than once, told apart by the one field it
 * narrows it with. Empty, the
one it does not narrow.
 */
export interface Narrowed {
  /** What it hears of. */
  readonly event?: string;
  /** The folder of the person's. */
  readonly folder?: string;
  /** One of the sites. */
  readonly host?: string;
  /** The type of document, such as diary. */
  readonly kind?: string;
  /** The list of tasks. */
  readonly list?: string;
  /** The folder of Tisty's own. */
  readonly root?: string;
}
