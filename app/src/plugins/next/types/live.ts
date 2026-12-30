// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
export interface LiveChangedArgs {
  /** What comes with it. */
  readonly kind: LiveKind;
  /**
   * What the call answers now, every page of it in one. With more, its items are only those that
   * are new or changed. Null when it is over.
   */
  readonly value: unknown;
  /** Which one, as live.watch named it. */
  readonly watch: string;
}

export interface LiveDropArgs {
  /** Which one, as live.watch named it. */
  readonly watch: string;
}

export interface LiveWatchArgs {
  /** The name of a call that reads what Tisty holds, as tasks.list. */
  readonly method: string;
  /** What to send it, as when calling it, but for after: every page of it comes at once. */
  readonly args?: Readonly<Record<string, unknown>>;
}

/** What comes with a change. */
export type LiveKind =
  /** The whole answer, in place of the one before. */
  | "whole"
  /**
   * Only the items that are new, or changed, since the one before. Only of what never loses nor
   * moves one. One with an id the page has takes its place.
   */
  | "more"
  /** Nothing more: it can no longer be read. The plugin need not drop it. */
  | "over";

/** What the plugin watches from now on. */
export interface Watching {
  /** Its name, which live.changed says each time. */
  readonly watch: string;
}
