import { invoke } from "@tauri-apps/api/core";
import type { PlaceCard, PlaceKind, PlaceState, PlaceUse } from "../plugins/kept/types";

/** A place Tisty found for what a plugin suggested, or the person looked for. Its ticket is what a yes names. */
export interface PlaceOffer {
  readonly ticket: string;
  readonly title: string;
  readonly at: string;
  /** Where it leads, when it is a link. */
  readonly leads: string | null;
  readonly there: boolean;
  readonly distro: string | null;
}

export interface PlacesShown {
  readonly sheet: string;
  readonly kind: PlaceKind;
  readonly uses: readonly PlaceUse[];
  /** Of the files that come from a folder, without the dot. Empty when all do. */
  readonly endings: readonly string[];
  readonly once: boolean;
  /** The place it asks anew about. */
  readonly again: { readonly title: string; readonly at: string } | null;
  /** Whether it asks for one place alone, also one this computer has yet to know. */
  readonly alone: boolean;
  readonly offers: readonly PlaceOffer[];
  /** The Linux distributions nobody looked in, since they are not running. */
  readonly stopped: readonly string[];
  /** Whether the folders above keep their name while the plugin listens to these. */
  readonly held: boolean;
  /** All it asks for was given before. */
  readonly whole: boolean;
  readonly had: readonly PlaceCard[];
}

/** A place the person gave a plugin, as Settings shows it. */
export interface PlaceSeen {
  readonly place: string;
  readonly title: string;
  readonly at: string;
  readonly uses: readonly PlaceUse[];
  readonly endings: readonly string[];
  readonly state: PlaceState;
  readonly distro: string | null;
}

export const pluginPlacedPick = (id: string, sheet: string): Promise<readonly PlaceOffer[]> =>
  invoke("plugin_placed_pick", { id, sheet });

export const pluginPlacedYes = (
  id: string,
  sheet: string,
  tickets: readonly string[],
): Promise<readonly PlaceCard[]> => invoke("plugin_placed_yes", { id, sheet, tickets });

export const pluginPlaced = (id: string): Promise<readonly PlaceSeen[]> =>
  invoke("plugin_placed", { id });

/** The whole path of a place, or of a file of it, for the person alone. Null when the plugin may not read there. */
export const pluginPlacedAt = (
  id: string,
  place: string,
  file: string | null,
): Promise<string | null> => invoke("plugin_placed_at", { id, place, file });

/** Shows it in the folder it is in, never opening it. */
export const pluginPlacedShow = (id: string, place: string, file: string | null): Promise<void> =>
  invoke("plugin_placed_show", { id, place, file });

/** All that the mirrors of a plugin take to one place. Null where none goes. */
export const pluginPlacedGoing = (
  id: string,
  place: string,
): Promise<{ readonly title: string; readonly paused: boolean } | null> =>
  invoke("plugin_placed_going", { id, place });

export const pluginPlacedPause = (id: string, place: string, paused: boolean): Promise<void> =>
  invoke("plugin_placed_pause", { id, place, paused });

export const pluginPlacedForget = (id: string, place: string): Promise<void> =>
  invoke("plugin_placed_forget", { id, place });

export const pluginPlacedPageGone = (id: string): Promise<void> =>
  invoke("plugin_placed_page_gone", { id });

/** The folders of a plugin in which something changed, on their way to it. */
export interface PluginPlacesTold {
  readonly ticket: string;
  readonly plugin: string;
  readonly places: readonly string[];
}

/** The places its page heard of, and the one it left without an answer. The others are told again in a while. */
export const pluginPlacesHeard = (
  ticket: string,
  heard: readonly string[],
  silent?: string,
): Promise<void> => invoke("plugin_places_heard", { ticket, heard, silent });
