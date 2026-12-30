import { invoke } from "@tauri-apps/api/core";
import type { EarlierEnd } from "../plugins/next/types";

/** A script approved before 1.1, as the person reads it before it is taken back. */
export interface EarlierShown {
  readonly earlier: string;
  readonly name: string;
  readonly distro: string | null;
  /** That distribution is no longer on this computer. */
  readonly gone: boolean;
  readonly programs: readonly string[];
  /** The files of this computer that call it now, each with the commands that do. */
  readonly files: readonly { readonly at: string; readonly commands: readonly string[] }[];
  /** What the person had there before, which comes back. */
  readonly returns: readonly { readonly at: string; readonly raw: string }[];
  /** One of those files cannot be read. */
  readonly unread: boolean;
}

export interface EarlierSheet {
  readonly ticket: string;
  /** The same for the same question, so the window knows one the person already said no to. */
  readonly print: string;
  /** Something else is in their place: only the approval goes. */
  readonly replaced: boolean;
  readonly scripts: readonly EarlierShown[];
}

export interface EarlierDone {
  readonly items: readonly EarlierEnd[];
  /** The files that call one still, or its name when Tisty could not get to it. */
  readonly left: readonly string[];
}

export const pluginEarlierYes = (id: string, ticket: string): Promise<EarlierDone> =>
  invoke("plugin_earlier_yes", { id, ticket });
