// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
export interface LiveChangedArgs {
  /** What comes with it. */
  readonly kind: LiveKind;
  /** What the call answers now, with every page of it. Null when it is over. */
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
  /** What to send it, as when calling it. No after: it always comes whole. */
  readonly args?: Readonly<Record<string, unknown>>;
}

/** What comes with a change. */
export type LiveKind =
  /** The whole answer, in place of the one before. */
  | "whole"
  /** Only what came after the one before, of what only grows. */
  | "more"
  /** Nothing more: it can no longer be read. The plugin need not drop it. */
  | "over";

/** What the plugin watches from now on. */
export interface Watching {
  /** Its name, which live.changed says each time. */
  readonly watch: string;
}
