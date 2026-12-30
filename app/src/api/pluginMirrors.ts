import { invoke } from "@tauri-apps/api/core";
import type { MirrorsSet, MirrorWay } from "../plugins/next/types";

/** Which documents a mirror takes, by what the person calls them. With no titles, all that meet the rest. */
export interface MirrorOf {
  /** Nothing for one with no title. */
  readonly titles: readonly (string | null)[];
  readonly folder: string | null;
  readonly under: string | null;
  readonly kinds: readonly string[];
  readonly tags: readonly string[];
  readonly fields: Readonly<Record<string, string | readonly string[]>>;
  readonly madeHere: boolean;
  readonly computers: boolean;
}

export interface MirrorPlace {
  readonly title: string;
  readonly at: string;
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
  readonly taken: "obeyed" | "runs" | null;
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
  /** What the person had said yes to by the same name: how many documents, and the places it goes to no more. */
  readonly was: { readonly docs: number; readonly gone: readonly string[] } | null;
}

export interface MirrorsShown {
  readonly sheet: string;
  readonly mirrors: readonly MirrorShown[];
  /** What the plugin is told when nothing has to be asked. */
  readonly done: MirrorsSet | null;
}

export const pluginMirroredYes = (id: string, sheet: string): Promise<MirrorsSet> =>
  invoke("plugin_mirrored_yes", { id, sheet });
