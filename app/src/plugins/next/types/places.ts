// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { Outcome } from "./shared";

export interface PlacesAskArgs {
  /** Whether the person picks files or a folder. */
  readonly kind: PlaceKind;
  /** What the plugin will do there, all of it. The picker says so. */
  readonly uses: readonly PlaceUse[];
  /**
   * Whether to look for what it suggests in each Linux distribution of this computer too. It needs
   * platform.wsl.
   */
  readonly distros?: boolean;
  /**
   * The endings of the files it takes, without the dot. Left out, any. For files, the picker shows
   * those first. For a folder to bring from, the person is told them and no mirror brings any other
   * from there: their last yes counts, and a folder already given for any stays so.
   */
  readonly endings?: readonly string[];
  /**
   * Whether it is for this time alone: it is forgotten when the page closes. Left out, it is for
   * good.
   */
  readonly once?: boolean;
  /** A place the plugin already has, to do more there or to say where it goes on this computer. */
  readonly place?: string;
  /**
   * Where the person may want to look. Tisty shows them all of it, those that are not there yet
   * apart, and never tells the plugin which are.
   */
  readonly suggest?: readonly Suggest[];
}

export interface PlacesChangedArgs {
  /** Which place, as places.list names it. */
  readonly place: string;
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
  /** The Linux distribution it is in, or null. */
  readonly distro: string | null;
  /** Whether it is files or a folder. */
  readonly kind: PlaceKind;
  /** Whether it is for this time alone. */
  readonly once: boolean;
  /** Its name for the other calls. Never where it is. */
  readonly place: string;
  /** How it stands on this computer. */
  readonly state: PlaceState;
  /** The name the plugin suggested it by, or null when the person looked for it. */
  readonly suggested: string | null;
  /** What the person sees it called: of a file, its name with its ending. */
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
  /** Where it goes on this computer is not known, as when its Linux distribution is gone. */
  | "unset"
  /** The person said it does not go on this computer. */
  | "not-here"
  /** The system does not let Tisty in. */
  | "barred"
  /**
   * What it was suggested by leads somewhere else now. It is read as before, and nothing is written
   * there until the person chooses again.
   */
  | "moved"
  /** It is in a Linux distribution that is not running. Tisty does not start it. */
  | "stopped";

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

/** A place a plugin suggests. */
export interface Suggest {
  /**
   * Where it is: {home}/notes, {env:NOTES_HOME|{home}/notes} for a folder a variable may move, or
   * {home}/notes-* for each whose name starts so.
   */
  readonly at: string;
  /**
   * What the plugin calls it: lowercase letters, digits and hyphens. It names the place on every
   * computer.
   */
  readonly place: string;
  /**
   * What the person sees it called, such as Notes, always with where it is. It takes no slashes.
   * Left out, or with a * in at, the name of its folder.
   */
  readonly title?: string;
}
