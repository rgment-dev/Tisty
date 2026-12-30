import { invoke } from "@tauri-apps/api/core";
import type { MirrorsSet, MirrorWay } from "../plugins/next/types";

/** Why no folder that a plugin keeps up to date moves on this computer. */
export type MirrorsStuck = "unread" | "newer" | "before";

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
}

export interface MirrorsShown {
  readonly sheet: string;
  readonly mirrors: readonly MirrorShown[];
  /** What the plugin is told when nothing has to be asked. */
  readonly done: MirrorsSet | null;
}

export const pluginMirroredYes = (id: string, sheet: string): Promise<MirrorsSet> =>
  invoke("plugin_mirrored_yes", { id, sheet });

/** What one mirror keeps: which documents, which way and in which folders. */
export interface MirrorKeeps {
  readonly way: MirrorWay;
  readonly of: MirrorOf;
  /** How many it takes now, or nothing while they are not looked for. */
  readonly docs: number | null;
  readonly places: readonly {
    readonly place: string;
    /** Nothing until the person chooses it on this computer. */
    readonly chosen: MirrorGone | null;
  }[];
}

export type MirrorPausedBy = "person" | "plugin";

/** One document or one folder of a mirror that stands still apart. */
export interface KeptPart {
  readonly doc: { readonly doc: string; readonly title: string | null } | null;
  readonly place: string | null;
  /** Both when both said it. */
  readonly by: readonly MirrorPausedBy[];
}

export interface KeptMirror {
  readonly mirror: string;
  /** Nothing for one this Tisty does not read. */
  readonly what: MirrorKeeps | null;
  readonly said: string;
  /** Something of it needs the person. */
  readonly waits: boolean;
  /** How many files stand as `said`, of all it has. */
  readonly like: number;
  readonly files: number;
  /** Who paused all of it, with nobody when it goes. */
  readonly paused: readonly MirrorPausedBy[];
  readonly parts: readonly KeptPart[];
}

/** All of a mirror, or one document or folder of it. */
export interface MirrorPart {
  readonly mirror: string;
  readonly doc?: string | null;
  readonly place?: string | null;
}

export const pluginMirrorsKept = (id: string): Promise<readonly KeptMirror[]> =>
  invoke("plugin_mirrors_kept", { id });

/** False when it was let go and another pause still holds it. */
export const pluginMirrorPause = (
  id: string,
  what: MirrorPart,
  paused: boolean,
): Promise<boolean> => invoke("plugin_mirror_pause", { id, what, paused });
