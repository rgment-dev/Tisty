import { invoke } from "@tauri-apps/api/core";
import { pluginMirrorPause } from "./pluginMirrors";
import type { ReviewLeaves } from "./reviews";

export type ClashSide = "doc" | "file";

/** Whether that side can stay, and why not; with no reason, its mirror does not go that way. */
interface Kept {
  readonly may: boolean;
  readonly why: string | null;
}

/** A script that a file would call, and whether the person's yes to it holds on this computer. */
export interface ScriptNamed {
  readonly name: string;
  /** Which of its lines, for one that has several. */
  readonly line: string | null;
  /** None was given here, it takes another one, or it cannot run now though nothing is to be asked again. */
  readonly yes: "holds" | "missing" | "lapsed" | "stopped";
}

/** A document and its file, when neither goes over the other. */
export interface ClashShown {
  readonly review: string;
  /** The name of the plugin whose mirror it is. */
  readonly by: string;
  readonly title: string;
  readonly place: string;
  readonly file: string;
  readonly why: "both" | "stranger" | "older" | "emptied";
  /** The prints of what is shown, which the answer hands back. */
  readonly here: string;
  readonly there: string;
  /** What goes is what the document says, and what comes what the file does. */
  readonly looked: ReviewLeaves["looked"];
  readonly veiled: boolean;
  readonly doc: Kept;
  /** What else keeping the document lets go, in words. */
  readonly warns: readonly string[];
  readonly outside: Kept;
}

/** Lines another program would run as it reads them. */
export interface YesRun {
  readonly kind: "header" | "block" | "line";
  /** The first of them, counted from one. */
  readonly at: number;
  readonly lines: readonly string[];
}

/** What names a document in one place of a mirror, for the person to leave it out there. */
export interface LeftOut {
  readonly plugin: string;
  readonly mirror: string;
  readonly doc: string;
  readonly place: string;
}

export type YesWhy = "gone" | "others" | "elsewhere" | "first" | "runs" | "file" | "alike" | "asks";

/** What a mirror keeps waiting for a yes: one question for every file of a document that would say the same. */
export interface YesShown {
  readonly review: string;
  readonly by: string;
  readonly title: string;
  readonly asks: "out" | "in";
  readonly files: readonly { readonly place: string; readonly file: string }[];
  readonly whys: readonly YesWhy[];
  readonly runs: readonly YesRun[];
  /** Those that what goes out calls. */
  readonly scripts: readonly ScriptNamed[];
  /** Which of the lines compared a program would run. */
  readonly marks: readonly number[];
  /** The print of all that is shown, which the yes hands back. */
  readonly print: string;
  readonly looked: ReviewLeaves["looked"];
  readonly veiled: boolean;
  readonly new: boolean;
  /** Where the document will be, when the file has none yet. */
  readonly becomes: { readonly folder: string | null; readonly leaves: LeftOut } | null;
  /** What is paused if a file that is not there any more is left so. */
  readonly leaves: LeftOut | null;
  /** The file says so already. */
  readonly same: boolean;
  readonly yes: Kept;
  /** Once let out, what the person changes in it later goes with no more asking. */
  readonly after: boolean;
}

/** Its passwords are for the person to say, whether they go or come: they are asked in the main window, whatever window this is. */
export interface KeysShown {
  readonly review: string;
  readonly asks: "keys";
}

export type WaitingShown = ClashShown | YesShown;

export const asksYes = (shown: WaitingShown): shown is YesShown => "asks" in shown;

export interface ClashTold {
  readonly review: string;
  readonly by: string;
  readonly file: string;
  /** With `covered` nothing waits: its passwords came in so, and the person may say something else. */
  readonly asks: "choose" | YesShown["asks"] | KeysShown["asks"] | "again" | "keysIn" | "covered";
  /** How many of those there are. */
  readonly covered: number;
}

const asksKeys = (shown: WaitingShown | KeysShown): shown is KeysShown =>
  "asks" in shown && shown.asks === "keys";

/** What to show of one, or, when it was asked of its passwords already, whether the person said something. */
export const waitingShown = async (review: string): Promise<WaitingShown | boolean> => {
  const shown: WaitingShown | KeysShown = await invoke("clash_shown", { review, bared: false });
  return asksKeys(shown) ? invoke("mirror_keys_ask", { review }) : shown;
};

export const clashShown = async (review: string, bared = false): Promise<WaitingShown> => {
  const shown: WaitingShown | KeysShown = await invoke("clash_shown", { review, bared });
  if (asksKeys(shown)) throw { code: "reviewChanged" };
  return shown;
};

export const clashSettle = ({ review, here, there }: ClashShown, keep: ClashSide): Promise<void> =>
  invoke("clash_settle", { review, keep, seen: { here, there } });

export const waitingLet = ({ review, print }: YesShown): Promise<void> =>
  invoke("waiting_let", { review, print });

/** The person's own pause of it in that place, which Settings lists and takes back. */
export const leaveOut = async ({ plugin, ...what }: LeftOut): Promise<void> => {
  await pluginMirrorPause(plugin, what, true);
};

export const clashesTold = (doc: string): Promise<ClashTold[]> => invoke("clashes_told", { doc });
