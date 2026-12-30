import { invoke } from "@tauri-apps/api/core";
import type { WriteAsked } from "../plugins/asking";
import type { FileSetAside, Settled } from "../plugins/next/types";

export type AsideDone = FileSetAside | Settled;

export interface AsideShown {
  readonly sheet: string;
  /** The change, or nothing when there is nothing to ask. */
  readonly looked: Omit<WriteAsked, "kind" | "plugin"> | null;
  /** What the plugin is told when nothing has to be asked. */
  readonly done: AsideDone | null;
}

/** A piece a plugin took out of a file, as the person sees it in Settings. */
export interface AsideKept {
  readonly aside: string;
  readonly plugin: string;
  readonly at: string;
  readonly says: string | null;
  readonly asideAt: string;
}

export type AsideLooked = Omit<WriteAsked, "kind" | "plugin"> & { readonly print: string };

/** Those of one plugin, or those whose plugin is not here any more. */
export const pluginAsides = (id: string | null): Promise<readonly AsideKept[]> =>
  invoke("plugin_asides", { id });

export const pluginAsideLook = (aside: string): Promise<AsideLooked | null> =>
  invoke("plugin_aside_look", { aside });

export const pluginAsideBack = (aside: string, print: string): Promise<void> =>
  invoke("plugin_aside_back", { aside, print });

export const pluginAsideYes = (id: string, sheet: string): Promise<AsideDone> =>
  invoke("plugin_aside_yes", { id, sheet });
