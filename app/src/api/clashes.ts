import { invoke } from "@tauri-apps/api/core";
import type { ReviewLeaves } from "./reviews";

export type ClashSide = "doc" | "file";

/** Whether that side can stay, and why not; with no reason, its mirror does not go that way. */
interface Kept {
  readonly may: boolean;
  readonly why: string | null;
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

export interface ClashTold {
  readonly review: string;
  readonly by: string;
  readonly file: string;
}

export const clashShown = (review: string, bared = false): Promise<ClashShown> =>
  invoke("clash_shown", { review, bared });

export const clashSettle = ({ review, here, there }: ClashShown, keep: ClashSide): Promise<void> =>
  invoke("clash_settle", { review, keep, seen: { here, there } });

export const clashesTold = (doc: string): Promise<ClashTold[]> => invoke("clashes_told", { doc });
