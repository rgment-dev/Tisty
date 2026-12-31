import { invoke } from "@tauri-apps/api/core";
import type { ScriptState } from "../plugins/next/types";

/** A script approved before each kept which plugin asked for it. */
export interface EarlierSeen {
  /** What names it: two of the same name, one in a distribution, have each their own. */
  readonly earlier: string;
  readonly name: string;
  readonly distro: string | null;
  readonly programs: readonly string[];
  readonly state: ScriptState;
}

/** One of them, as the person reads it before it is taken back. */
export interface EarlierShown {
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
  readonly script: EarlierShown;
}

export const pluginEarlier = (): Promise<readonly EarlierSeen[]> => invoke("plugin_earlier");

export const pluginEarlierLook = (earlier: string): Promise<EarlierSheet> =>
  invoke("plugin_earlier_look", { earlier });

/** What still calls it, and keeps it approved: none when it is gone. */
export const pluginEarlierYes = (ticket: string): Promise<readonly string[]> =>
  invoke("plugin_earlier_yes", { ticket });
