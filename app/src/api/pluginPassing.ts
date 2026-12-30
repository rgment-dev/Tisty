import { invoke } from "@tauri-apps/api/core";
import type { OpenPlugin } from "./pluginOpened";

/** What is done with a password found in what a plugin reads. */
export type PassingWord = "covered" | "leftOut" | "asIs";

/** How somebody that reads it could take it off this computer. */
export type PassingWay = "talks" | "sites" | "shares" | "runs" | "writes";

export interface PassingReader {
  readonly name: string;
  readonly ways: readonly PassingWay[];
  readonly sites: readonly string[];
}

export interface PassingThing {
  readonly title: string;
  readonly keys: readonly { readonly named: string; readonly line: number }[];
  readonly more: number;
}

/** What the person is asked, as Rust holds it. */
export interface PluginPassing {
  readonly ticket: string;
  readonly plugin: Required<Pick<OpenPlugin, "id" | "name" | "provenance">>;
  readonly things: readonly PassingThing[];
  readonly more: number;
  readonly from: "folder" | "attached" | "talk";
  readonly fromTitle: string;
  readonly readers: {
    readonly own: PassingReader;
    readonly others: Readonly<Record<string, PassingReader>>;
    readonly agents: boolean;
    readonly travels: boolean;
  };
  /** Whether «as it is» may hold for what comes next too. */
  readonly lasts: boolean;
}

export interface PassingKept {
  readonly place: string;
  readonly title: string;
  readonly word: PassingWord;
}

export const pluginPassing = (): Promise<PluginPassing | null> => invoke("plugin_passing");

export const pluginPassingAnswer = (
  ticket: string,
  word: PassingWord,
  lasting: boolean,
): Promise<void> => invoke("plugin_passing_answer", { ticket, word, lasting });

export const pluginPassingKept = (id: string): Promise<readonly PassingKept[]> =>
  invoke("plugin_passing_kept", { id });

export const pluginPassingForget = (id: string, place: string): Promise<void> =>
  invoke("plugin_passing_forget", { id, place });
