// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { Thing } from "./shared";

export interface DraftsDropArgs {
  /** Which one, as drafts.hold named it. */
  readonly draft: string;
}

export interface DraftsGetArgs {
  /**
   * The document, for all that is held of it, of what is in it and of what is to go in it, or one
   * entry, for that one alone. Left out, all the plugin holds.
   */
  readonly of?: Thing;
}

export interface DraftsHoldArgs {
  /** What is written so far, whole. */
  readonly text: string;
  /** Where it goes once it is saved. */
  readonly to: DraftFor;
  /** One already held, by its name, to go on with it. Left out, it is a new one. */
  readonly draft?: string;
  /**
   * The print of the last text this page took: of what was there when the person began to write, or
   * of a draft it goes on with. Of an entry, its own or the one of its document. Typing does not
   * change it. Of what is not there yet, none.
   */
  readonly print?: string;
  /**
   * What was there when the person began to write, whole, instead of its print, for who kept the
   * words and not the print.
   */
  readonly was?: string;
  /**
   * What Tisty does with it once this page closes. Left out, save. With several pages, the most
   * careful of what they said.
   */
  readonly whenClosed?: WhenClosed;
  /**
   * True when half of these words and half of others would mean nothing, as in a drawing or a table
   * of data: Tisty never puts them together with what somebody else wrote. They are saved while
   * their place says what it did, and wait once it does not. Once a page says so, it holds for that
   * draft. A block is always so.
   */
  readonly whole?: boolean;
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
  /**
   * Names that text. A page that takes it sends this from then on; one that does not goes on with
   * the one it had.
   */
  readonly print: string;
  /** Whether what it was written over is still there. */
  readonly state: DraftState;
  /** What is written so far. Another page may have written part of it. */
  readonly text: string;
  /** Where it goes once it is saved. */
  readonly to: DraftFor;
  /** What Tisty does with it once its page closes. */
  readonly whenClosed: WhenClosed;
  /** Whether Tisty never puts it together with what somebody else wrote. */
  readonly whole: boolean;
}

/** Where a draft goes once it is saved. */
export type DraftFor =
  /** A document or an entry that is there. */
  | {
      /** The document, or the entry. */
      readonly of: Thing;
      readonly block?: never;
      readonly doc?: never;
      readonly kind?: never;
      readonly note?: never;
      readonly title?: never;
    }
  /** The block this window has open. Only that window is given it. */
  | {
      /** Which one. */
      readonly block: TheBlock;
      readonly of?: never;
      readonly doc?: never;
      readonly kind?: never;
      readonly note?: never;
      readonly title?: never;
    }
  /** An entry that is not there yet, in a document that is. */
  | {
      /**
       * The id of the document that takes it, as docs.addEntry takes it in place of kind. It goes
       * in no other: once that one is gone, it waits. Only one whose entries are notes takes it: a
       * section needs a heading, and a day its date.
       */
      readonly doc: string;
      readonly of?: never;
      readonly block?: never;
      readonly kind?: never;
      readonly note?: never;
      readonly title?: never;
    }
  /** An entry that is not there yet, in the document of a type. */
  | {
      /**
       * The type of document that takes it, as docs.addEntry takes it. Which one, when there are
       * several, Tisty says.
       */
      readonly kind: string;
      /** Whether it is a short note and not words, as docs.addEntry takes it. */
      readonly note?: boolean;
      /**
       * How to name the document that takes it, if there is none yet, as docs.addEntry takes it.
       */
      readonly title?: string;
      readonly of?: never;
      readonly block?: never;
      readonly doc?: never;
    };

/** Whether what a draft was written over is still there. */
export type DraftState =
  /** It is, and says the same. */
  | "same"
  /**
   * It is, and says something else by now. Saving puts both together, or waits if the draft is
   * whole.
   */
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

/** The block a window of the plugin has open. */
export type TheBlock =
  /** The one of the window that asks. */
  "open";

/** What Tisty does by itself with what is held once its page closes. */
export type WhenClosed =
  /**
   * It is saved when it goes in cleanly, and kept when it does not. Of a block, without
   * blocks.write, it is as ask.
   */
  | "save"
  /** It is kept, and nobody is asked. */
  | "keep"
  /** It is kept, and the window of a block asks the person before it closes over it. */
  | "ask";
