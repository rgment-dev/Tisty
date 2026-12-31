// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";
import type { Thing } from "./shared";

export interface StoreDeleteArgs extends Before.StoreDeleteArgs {
  /** What it hangs from. Left out, what hangs from nothing. */
  readonly of?: Thing;
}

export interface StoreGetAllArgs {
  /** The next of the page before. Left out, from the start. */
  readonly after?: string;
  /** Only what is kept under this name, whatever it hangs from. Left out, all. */
  readonly key?: string;
}

export interface StoreGetArgs extends Before.StoreGetArgs {
  /** What it hangs from. Left out, what hangs from nothing. */
  readonly of?: Thing;
}

export interface StoreListArgs {
  /** Only the names kept under this. Left out, those that hang from nothing. */
  readonly of?: Thing;
  /**
   * True for those that go to the person's other computers, false for those that stay on this one.
   * Left out, both.
   */
  readonly synced?: boolean;
}

export interface StoreSetArgs extends Before.StoreSetArgs {
  /**
   * What it hangs from: a task, a document, an entry or a folder the plugin may read. It leaves
   * with it for good.
   */
  readonly of?: Thing;
  /**
   * Whether it goes to the person's other computers: true needs store.synced, false keeps it on
   * this one alone and takes it from the others. Left out, it stays where it was, and something new
   * stays on this computer, or goes to the others when the plugin has only store.synced.
   */
  readonly sync?: boolean;
}

/** One page of a list that can be read to its end. */
export interface ListOfStoreCard {
  /** What this page holds. */
  readonly items: readonly StoreCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** Something the plugin keeps, with its name and its place. */
export interface StoreCard {
  /** The name it is kept under. */
  readonly key: string;
  /** What it hangs from, or null when it hangs from nothing. */
  readonly of: Thing | null;
  /** Whether it goes to the person's other computers. */
  readonly synced: boolean;
  /** What was kept. */
  readonly value: unknown;
}
