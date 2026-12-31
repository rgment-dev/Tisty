import { invoke } from "@tauri-apps/api/core";
import type { AgentsAsked } from "../plugins/asking/asking";
import type { Settled, Thing } from "../plugins/kept/types";
import type { Refusal } from "../refusal";
import type { Line } from "./linkedFiles";
import type { Provenance } from "./pluginKeeping";
import type { OpenPlugin } from "./pluginOpened";
import type { AgentsWritten } from "./plugins";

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
    /** The lines end another way too, beside what changes in them. */
    readonly endings: boolean;
    /** What goes and what comes, each whole, when they are too many lines to set side by side. */
    readonly long: { readonly goes: string; readonly comes: string } | null;
  };
}

/** What a plugin proposed, as the person is to see it. */
export interface ReviewShown {
  readonly review: string;
  /** The name of the plugin it comes from, or its id when it is not here. */
  readonly by: string;
  /** Which one that is and who answers for it, while it is here. */
  readonly from: Pick<OpenPlugin, "id" | "provenance"> | null;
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
  /** What another program does with the file its words go to. */
  readonly taken: "obeyed" | "run" | null;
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

/** The document made from it, for a plugin that may read it. `doc` is the one that came out of the draft of an agent. */
export const pluginReviewMade = (
  id: string,
  review: string,
  doc: string | null,
): Promise<readonly Thing[]> => invoke("plugin_review_made", { id, review, doc });

/** A call of a plugin that waits, judged anew over what is there now. */
export interface CallShown {
  readonly review: string;
  /** The id of the plugin it comes from. */
  readonly plugin: string;
  /** Its name, or its id when it is not here. */
  readonly by: string;
  readonly provenance: Provenance;
  readonly title: string;
  readonly at: string;
  readonly print: string;
  /** What the person is asked, with the ticket their yes hands back. None when it can only be left. */
  readonly question:
    | ({ readonly ticket: string; readonly print: string } & Omit<AgentsAsked, "plugin">)
    | null;
  /** Some document of it changed since it was left. */
  readonly stale: boolean;
  /** Why it can only be left. */
  readonly shut: Refusal | null;
}

/** None when there is nothing left to do: Tisty takes it out as done. */
export const callShown = (review: string): Promise<CallShown | null> =>
  invoke("call_shown", { review });

export const callTake = (review: string, ticket: string): Promise<AgentsWritten> =>
  invoke("call_take", { review, ticket });

/** Leaves a call waiting for the person, who pressed nothing. */
export const pluginCallLeft = (id: string, method: string, args: unknown): Promise<Settled> =>
  invoke("plugin_call_left", { id, method, args: args ?? null });
