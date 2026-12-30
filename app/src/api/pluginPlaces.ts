import { invoke } from "@tauri-apps/api/core";
import type { PlaceCard, PlaceKind, PlaceState, PlaceUse } from "../plugins/next/types";

/** A place Tisty found for what a plugin suggested, or the person looked for. Its ticket is what a yes names. */
export interface PlaceOffer {
  readonly ticket: string;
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
  readonly once: boolean;
  /** What the place it asks anew about is called. */
  readonly again: string | null;
  readonly offers: readonly PlaceOffer[];
  /** The Linux distributions nobody looked in, since they are not running. */
  readonly stopped: readonly string[];
  /** All it asks for was given before. */
  readonly whole: boolean;
  readonly had: readonly PlaceCard[];
}

/** A place the person gave a plugin, as Settings shows it. */
export interface PlaceSeen {
  readonly place: string;
  readonly at: string;
  readonly uses: readonly PlaceUse[];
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

/** A place as Tisty's own menu of it says it. */
export interface PlaceMenued {
  readonly title: string;
  readonly at: string;
  /** Null when the plugin keeps nothing in step there, so there is nothing to pause. */
  readonly paused: boolean | null;
}

/** The place a file of it was pointed at in, for Tisty's own menu. Null when the plugin may not read there. */
export const pluginPlacedMenu = (
  id: string,
  place: string,
  file: string | null,
): Promise<PlaceMenued | null> => invoke("plugin_placed_menu", { id, place, file });

/** What the person said in that menu. */
export const pluginPlacedPause = (id: string, place: string, paused: boolean): Promise<void> =>
  invoke("plugin_placed_pause", { id, place, paused });

export const pluginPlacedForget = (id: string, place: string): Promise<void> =>
  invoke("plugin_placed_forget", { id, place });

export const pluginPlacedPageGone = (id: string): Promise<void> =>
  invoke("plugin_placed_page_gone", { id });
