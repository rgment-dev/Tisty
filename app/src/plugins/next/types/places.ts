// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { Outcome } from "./shared";

export interface PlacesAskArgs {
  /** Whether the person picks files or a folder. */
  readonly kind: PlaceKind;
  /** What the plugin will do there, all of it. The picker says so. */
  readonly uses: readonly PlaceUse[];
  /** The endings of the files it takes, without the dot. Left out, any. */
  readonly endings?: readonly string[];
  /**
   * Whether it is for this time alone: it is forgotten when the page closes. Left out, it is for
   * good.
   */
  readonly once?: boolean;
  /** A place the plugin already has, to do more there or to say where it goes on this computer. */
  readonly place?: string;
  /**
   * Where the person may want to look, each a path that may start with {home}. Tisty shows them
   * those that are there, and never tells the plugin which.
   */
  readonly suggest?: readonly string[];
}

export type PlacesListArgs = Record<string, never>;

/** One page of a list that can be read to its end. */
export interface ListOfPlaceCard {
  /** What this page holds. */
  readonly items: readonly PlaceCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** A place outside Tisty the person chose for the plugin. */
export interface PlaceCard {
  /** Whether it is files or a folder. */
  readonly kind: PlaceKind;
  /** Whether it is for this time alone. */
  readonly once: boolean;
  /** Its name for the other calls. Never where it is. */
  readonly place: string;
  /** How it stands on this computer. */
  readonly state: PlaceState;
  /** What the person sees it called. */
  readonly title: string;
  /** What the person lets the plugin do there. */
  readonly uses: readonly PlaceUse[];
}

/** Whether the person picks files or a folder. */
export type PlaceKind =
  /** Files, each by itself. */
  | "files"
  /** A folder, with all that is in it, what comes later too. */
  | "folder";

/** How a place stands on this computer. */
export type PlaceState =
  /** It is there. */
  | "ready"
  /** It was chosen, and it is not there now. */
  | "missing"
  /** It was chosen on another computer, and nobody said where it goes on this one. */
  | "unset"
  /** The person said it does not go on this computer. */
  | "not-here"
  /** The system does not let Tisty in. */
  | "barred";

/** What a plugin does in a place. */
export type PlaceUse =
  /** Reads what is there. It needs files.read, or files.pick when it is for once. */
  | "read"
  /** Brings what is there into Tisty. It needs mirror.in. */
  | "in"
  /** Writes there. It needs mirror.out. */
  | "out"
  /** Writes there texts that another program reads and obeys. It needs mirror.obeyed. */
  | "obeyed"
  /** Writes there what another program runs, and its settings. It needs mirror.runnable. */
  | "runnable";

/** What the person chose. */
export interface PlacesChosen {
  /** How it ended. */
  readonly answer: Outcome;
  /** What they chose. Empty when they said no. */
  readonly items: readonly PlaceCard[];
}
