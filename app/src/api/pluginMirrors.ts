import { invoke } from "@tauri-apps/api/core";
import type { MirrorsSet, MirrorWay } from "../plugins/next/types";

/** Why folders that a plugin keeps up to date stand still on this computer: all of them, or those of some plugins. */
export type MirrorsStuck =
  | { readonly why: "unread" | "newer" }
  | { readonly why: "unready"; readonly plugins: readonly string[] };

export const pluginMirrorsStuck = (): Promise<MirrorsStuck | null> =>
  invoke("plugin_mirrors_stuck");

export interface MirrorLimit {
  readonly title: string | null;
}

/** Which documents a mirror takes, by what the person calls them. With no titles, all that meet the rest. */
export interface MirrorOf {
  /** Nothing for one with no title. */
  readonly titles: readonly (string | null)[];
  /** A limit, with no name when what it says has none. */
  readonly folder: MirrorLimit | null;
  readonly under: MirrorLimit | null;
  readonly kinds: readonly string[];
  readonly tags: readonly string[];
  readonly fields: Readonly<Record<string, string | readonly string[]>>;
  readonly madeHere: boolean;
  readonly computers: boolean;
}

/** A place by its name and its path, or nothing when the person took it back. */
export interface MirrorGone {
  readonly title: string;
  readonly at: string;
}

export interface MirrorTarget {
  /** The file, with the names of what each document fills in. */
  readonly path: string;
  /** The words the plugin puts on top of every file. */
  readonly head: string | null;
}

export interface MirrorPlace {
  readonly title: string;
  readonly at: string;
  readonly to: readonly MirrorTarget[];
  /** The person had not said yes to it in this mirror. */
  readonly fresh: boolean;
}

export type MirrorDone = "makes" | "changes" | "adopts" | "brings" | "joins" | "removes" | "waits";

export interface MirrorFile {
  readonly title: string | null;
  readonly at: string;
  readonly does: MirrorDone;
  /** Why it waits. */
  readonly said: string | null;
  /** Another program obeys it, or runs it. */
  readonly taken: "obeyed" | "runnable" | null;
}

export interface MirrorLands {
  readonly folders: readonly { readonly id: string; readonly path: string }[];
  /** It may leave them in no folder. */
  readonly root: boolean;
  /** The one the person chose before. */
  readonly chosen: { readonly folder?: string } | null;
}

export interface MirrorShown {
  readonly way: MirrorWay;
  readonly asks: { readonly out: boolean; readonly back: boolean };
  readonly first: boolean;
  readonly of: MirrorOf;
  readonly docs: number;
  readonly files: number;
  readonly places: readonly MirrorPlace[];
  /** The first files of it. */
  readonly some: readonly MirrorFile[];
  /** How many files are not among those. */
  readonly more: number;
  /** What the person had said yes to by the same name: how many documents, and the places it goes to no more. */
  readonly was: { readonly docs: number; readonly gone: readonly (MirrorGone | null)[] } | null;
  /** Where in Tisty it may leave what it brings, for one that brings what is not a document yet. */
  readonly lands: MirrorLands | null;
}

export interface MirrorsShown {
  readonly sheet: string;
  readonly mirrors: readonly MirrorShown[];
  /** What the plugin is told when nothing has to be asked. */
  readonly done: MirrorsSet | null;
}

/** `lands` is the folder chosen for each mirror, in their order; nothing is no folder. */
export const pluginMirroredYes = (
  id: string,
  sheet: string,
  lands: readonly (string | null)[],
): Promise<MirrorsSet> => invoke("plugin_mirrored_yes", { id, sheet, lands });
