import { invoke } from "@tauri-apps/api/core";
import type { SignedIn } from "../plugins/kept/types";

/** A site the key goes to. */
export interface AccountSite {
  readonly host: string;
  /** The same name in its own letters, when it is written in others. */
  readonly named: string | null;
  /** The one the person signs in at, one the service itself says its keys come from, or any other. */
  readonly is: "same" | "published" | "other";
}

/** What the person is asked: where they would sign in, and all the key would open. */
export interface AccountShown {
  readonly sheet: string;
  readonly service: string;
  readonly sites: readonly AccountSite[];
  /** What the plugin asks the service for, in the service's own words. */
  readonly scopes: readonly string[];
  /** Tisty asks for each thing this plugin sends, for it talks or talked with an agent. */
  readonly asks: boolean;
}

/** An account a plugin has, as Settings shows it. */
export interface PluginAccount {
  readonly name: string;
  readonly service: string;
  readonly sites: readonly string[];
}

/** Opens their browser, and ends when they are done there. */
export const pluginAccountOpen = (id: string, sheet: string): Promise<SignedIn> =>
  invoke("plugin_account_open", { id, sheet });

export const pluginAccountLeave = (id: string, sheet: string): Promise<void> =>
  invoke("plugin_account_leave", { id, sheet });

export const pluginAccounts = (id: string): Promise<readonly PluginAccount[]> =>
  invoke("plugin_accounts", { id });

export const pluginAccountForget = (id: string, name: string): Promise<void> =>
  invoke("plugin_account_forget", { id, name });
