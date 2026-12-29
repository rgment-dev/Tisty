// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { Thing } from "./shared";

export interface DraftsDropArgs {
  /** Which one, as drafts.hold named it. */
  readonly draft: string;
}

export interface DraftsGetArgs {
  /** The document. Left out, all the plugin holds. */
  readonly of?: Thing;
}

export interface DraftsHoldArgs {
  /** What is written so far, whole. */
  readonly text: string;
  /** Where it goes once it is saved. */
  readonly to: DraftFor;
  /** One already held, by its name, to go on with it. Left out, it is a new one. */
  readonly draft?: string;
  /** The print of what was there when the person began to write. Of what is not there yet, none. */
  readonly print?: string;
}

export interface DraftsSaveArgs {
  /** Which one, as drafts.hold named it. */
  readonly draft: string;
}

/** Something written and not saved yet. */
export interface DraftCard {
  /** When it was last held, in UTC. */
  readonly at: string;
  /** Its name for the other calls. */
  readonly draft: string;
  /** Whether what it was written over is still there. */
  readonly state: DraftState;
  /** What is written so far. */
  readonly text: string;
  /** Where it goes once it is saved. */
  readonly to: DraftFor;
}

/** Where a draft goes once it is saved. */
export type DraftFor =
  /** A document or an entry that is there. */
  | {
      /** The document, or the entry. */
      readonly of: Thing;
      readonly kind?: never;
    }
  /** An entry that is not there yet. */
  | {
      /**
       * The type of document that takes it, or the document itself, as docs.addEntry takes them.
       */
      readonly kind: string;
      readonly of?: never;
    };

/** Whether what a draft was written over is still there. */
export type DraftState =
  /** It is, and says the same. */
  | "same"
  /** It is, and says something else by now. Saving puts both together. */
  | "changed"
  /** It is not there any more. */
  | "lost";

/** One page of a list that can be read to its end. */
export interface ListOfDraftCard {
  /** What this page holds. */
  readonly items: readonly DraftCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}
