import { invoke } from "@tauri-apps/api/core";
import type { FilePart, MirrorsSet, MirrorWay, PlaceState, Settled } from "../plugins/kept/types";
import type { ScriptNamed } from "./clashes";
import type { PlacesShown } from "./pluginPlaces";

/** Why folders that a plugin keeps up to date stand still on this computer: all of them, or those of some plugins. */
export type MirrorsStuck =
  | { readonly why: "unread" | "newer" }
  | { readonly why: "unready" | "denied" | "anew"; readonly plugins: readonly string[] };

export const pluginMirrorsStuck = (): Promise<MirrorsStuck | null> =>
  invoke("plugin_mirrors_stuck");

export interface MirrorLimit {
  readonly title: string | null;
}

/** Which documents a mirror takes, by what the person calls them. With no titles, all that meet the rest. */
export interface MirrorOf {
  /** Nothing for one with no title. */
  readonly titles: readonly (string | null)[];
  /** What the plugin keeps for itself, by its own names. */
  readonly own: readonly string[];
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
  /** The only piece of the file it keeps. */
  readonly part: FilePart | null;
  /** Those that piece may call. */
  readonly scripts: readonly ScriptNamed[];
}

export interface MirrorPlace {
  readonly title: string;
  readonly at: string;
  readonly to: readonly MirrorTarget[];
  /** Of the files that come from it, without the dot. Empty when all do. */
  readonly endings: readonly string[];
  /** The person had not said yes to it in this mirror. */
  readonly fresh: boolean;
}

export type MirrorDone = "makes" | "changes" | "adopts" | "brings" | "joins" | "removes" | "waits";

export interface MirrorFile {
  readonly title: string | null;
  readonly at: string;
  readonly part: FilePart | null;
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
  /** Its plugin writes the files in a form of its own, and not as the documents say. */
  readonly shaped: boolean;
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
  /** The files that are new in its place become documents of its folder. */
  readonly new: boolean;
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

/** What one mirror keeps: which documents, which way and in which folders. */
export interface MirrorKeeps {
  readonly way: MirrorWay;
  readonly of: MirrorOf;
  /** It brings the files of its places, and `of` says nothing. */
  readonly comes: boolean;
  /** The files that are new in its place become documents of its folder. */
  readonly new: boolean;
  /** How many it takes now, or nothing while they are not looked for. */
  readonly docs: number | null;
  readonly places: readonly {
    readonly place: string;
    /** Nothing until the person chooses it on this computer. */
    readonly chosen:
      | (MirrorGone & {
          readonly state: PlaceState;
          readonly brings: boolean;
          readonly endings: readonly string[];
        })
      | null;
    /** The person said that it does not go on this computer. */
    readonly notHere: boolean;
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

/** Before every change, once for each document, or never, with or without a notice of what it did. */
export type MirrorAsking = "each" | "first" | "tells" | "free";

/** What the person types in the plugin, what the plugin does by itself, or what came in from another of its folders. */
export type MirrorLetOut = "sheet" | "plugin" | "mirror";

export interface MirrorLeeway {
  /** Nothing for one that asks in one of its two ways alone. */
  readonly asking: MirrorAsking | null;
  readonly offers: readonly MirrorAsking[];
  readonly lets: readonly { readonly what: MirrorLetOut; readonly on: boolean }[];
  /** What comes from another computer waits here whatever is chosen. */
  readonly elsewhere: boolean;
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
  /** What waits for the person to decide, each by the name its window is asked for with. */
  readonly reviews: readonly string[];
  /** `said` is of those. */
  readonly decides: boolean;
  /** How many are not brought again, as the person took their document away. */
  readonly letGo: number;
  /** How many passwords came in covered, whose files only come in since. */
  readonly covered: number;
  /** Those files of which the person said nothing, each by the name its window is asked for with. */
  readonly covers: readonly string[];
  /** Who paused all of it, with nobody when it goes. */
  readonly paused: readonly MirrorPausedBy[];
  readonly parts: readonly KeptPart[];
  /** Nothing until the person says yes to it on this computer. */
  readonly leeway: MirrorLeeway | null;
}

/** All of a mirror, or one document or folder of it. */
export interface MirrorPart {
  readonly mirror: string;
  readonly doc?: string | null;
  readonly place?: string | null;
}

export const pluginMirrorsKept = (id: string): Promise<readonly KeptMirror[]> =>
  invoke("plugin_mirrors_kept", { id });

export const pluginMirrorAsks = (id: string, mirror: string, asking: MirrorAsking): Promise<void> =>
  invoke("plugin_mirror_asks", { id, mirror, asking });

export const pluginMirrorLets = (
  id: string,
  mirror: string,
  what: MirrorLetOut,
  on: boolean,
): Promise<void> => invoke("plugin_mirror_lets", { id, mirror, what, on });

/** False when it was let go and another pause still holds it. */
export const pluginMirrorPause = (
  id: string,
  what: MirrorPart,
  paused: boolean,
): Promise<boolean> => invoke("plugin_mirror_pause", { id, what, paused });

/** Asks for the folder of one place of a mirror, by the same sheet its plugin would open. */
export const pluginMirrorPlace = (
  id: string,
  mirror: string,
  place: string,
): Promise<PlacesShown> => invoke("plugin_mirror_place", { id, mirror, place });

/** The person says that a place of a mirror does not go on this computer. */
export const pluginMirrorNotHere = (id: string, mirror: string, place: string): Promise<void> =>
  invoke("plugin_mirror_not_here", { id, mirror, place });

export interface MirrorUndoneFile {
  readonly title: string | null;
  readonly at: string;
  /** The only piece of it that would go. */
  readonly part: string | null;
  /** Why it stays, or nothing for one that goes. */
  readonly stays: string | null;
  /** Another program obeys it, or runs it. */
  readonly taken: "obeyed" | "runnable" | null;
}

/** A mirror to undo, or the files of some things or one place of it. */
export interface MirrorUndone {
  readonly sheet: string;
  /** The mirror goes, and not only some files. */
  readonly whole: boolean;
  readonly removes: boolean;
  /** One of several cannot go, so none does and there is nothing to say yes to. */
  readonly halts: boolean;
  /** Those things alone. Empty when it is about none in particular. */
  readonly of: readonly MirrorLimit[];
  readonly docs: number;
  readonly places: readonly MirrorGone[];
  /** How many files go. */
  readonly goes: number;
  /** How many pieces go. A file with nothing else in it goes too. */
  readonly pieces: number;
  /** How many files stay, also those that only lose some of their pieces. */
  readonly stays: number;
  /** Every file that goes, and then those that stay. */
  readonly some: readonly MirrorUndoneFile[];
  /** How many that stay are not among those. */
  readonly more: number;
}

export const pluginUndoneYes = (id: string, sheet: string): Promise<Settled> =>
  invoke("plugin_undone_yes", { id, sheet });

/** A mirror the person wants to remove in Settings. */
export interface MirrorRemoval extends MirrorUndone {
  /** Its files may be taken away too. */
  readonly mayTake: boolean;
}

/** What removing it would do. Nothing is done until the person says yes to it. */
export const pluginMirrorRemoval = (
  id: string,
  mirror: string,
  remove: boolean,
): Promise<MirrorRemoval> => invoke("plugin_mirror_removal", { id, asked: { mirror, remove } });

export const pluginMirrorRemove = (id: string, sheet: string): Promise<void> =>
  invoke("plugin_mirror_remove", { id, sheet });
