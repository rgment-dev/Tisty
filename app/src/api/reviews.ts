import { invoke } from "@tauri-apps/api/core";
import type { Refusal } from "../refusal";
import type { Line } from "./linkedFiles";

export type ReviewPick = "mine" | "theirs" | "both";

/** What a yes would leave there, and what it would be written over: the yes hands both prints back. */
export interface ReviewLeaves {
  readonly text: string;
  readonly over: string | null;
  /** Two texts put together may say a line twice, or lose one. */
  readonly uneven: boolean;
  readonly looked: {
    readonly lines: readonly Line[];
    readonly onlyEndings: boolean;
    readonly cut: boolean;
    /** All that comes in, when it is too long to compare. */
    readonly whole?: string;
  };
}

/** What a plugin proposed, as the person is to see it. */
export interface ReviewShown {
  readonly review: string;
  /** The id of the plugin it comes from. */
  readonly by: string;
  readonly title: string;
  readonly folder: string | null;
  readonly new: boolean;
  readonly why: string | null;
  readonly at: string;
  readonly print: string;
  readonly stands: "takes" | "joins" | "torn" | "there" | "lost";
  readonly torn: readonly {
    readonly was: string;
    readonly mine: string;
    readonly theirs: string;
  }[];
  /** None while there is still something to pick, or nothing to take. */
  readonly leaves: ReviewLeaves | null;
  /** Why it can only be left. */
  readonly shut: Refusal | null;
  readonly veiled: boolean;
}

export interface ReviewTold {
  readonly review: string;
  readonly by: string;
  readonly title: string;
}

export const reviewShown = (
  review: string,
  picks: readonly ReviewPick[] = [],
  bared = false,
): Promise<ReviewShown> => invoke("review_shown", { review, picks, bared });

export const reviewTake = (
  review: string,
  picks: readonly ReviewPick[],
  { text, over }: ReviewLeaves,
): Promise<void> => invoke("review_take", { review, picks, seen: { text, over } });

export const reviewLeave = (review: string, print: string): Promise<void> =>
  invoke("review_leave", { review, print });

/** What plugins proposed in one document, or to make in one folder; with neither, what goes in no folder. */
export const reviewsTold = (at: { doc?: string; folder?: string }): Promise<ReviewTold[]> =>
  invoke("reviews_told", { doc: at.doc ?? null, folder: at.folder ?? null });
