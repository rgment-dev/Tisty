// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { Outcome } from "./shared";

export interface ProcessesKeepArgs {
  /** The name of the script. It ends in .ps1, .sh, .py or .js, and that says what runs it. */
  readonly name: string;
  /** The script, whole, up to 64 KB of UTF-8. The person reads all of it before they say yes. */
  readonly script: string;
  /** Where it runs, a place as places.list names it. Left out, an empty folder of Tisty's. */
  readonly place?: string;
}

/** A script the person approved. */
export interface ScriptKept {
  /** How it ended. */
  readonly answer: Outcome;
  /** The line another program runs it with, the same for good, or null when they said no. */
  readonly line: string | null;
}
