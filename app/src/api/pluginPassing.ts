import { invoke } from "@tauri-apps/api/core";
import type { OpenPlugin } from "./pluginOpened";

/** What is done with a password found in what a plugin reads. */
export type PassingWord = "covered" | "leftOut" | "asIs";

/**
 * Where what holds it goes: to the plugin, to a document of Tisty's, or to a file of the person's, which with `shaped` the
 * plugin makes once it read it. `marked` and `showing` go to a document too and cannot be covered: a file with marks
 * already, and a password a mark would leave in sight.
 */
export type PassingToward = "read" | "in" | "marked" | "showing" | "out" | "shaped";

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
  readonly toward: PassingToward;
  /** What can be done with it, and first what is chosen until the person says another. */
  readonly words: readonly PassingWord[];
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
  readonly toward: PassingToward;
  readonly place: string;
  readonly title: string;
  /** Of whatever comes from there, or null when it was only said of some files. */
  readonly word: PassingWord | null;
  /** How many files of it have a word of their own. */
  readonly files: number;
}

export const pluginPassing = (): Promise<PluginPassing | null> => invoke("plugin_passing");

/** With no word, the person closed it. */
export const pluginPassingAnswer = (
  ticket: string,
  word: PassingWord | null,
  lasting: boolean,
): Promise<void> => invoke("plugin_passing_answer", { ticket, word, lasting });

export const pluginPassingKept = (id: string): Promise<readonly PassingKept[]> =>
  invoke("plugin_passing_kept", { id });

export const pluginPassingForget = (
  id: string,
  toward: PassingToward,
  place: string,
): Promise<void> => invoke("plugin_passing_forget", { id, toward, place });
