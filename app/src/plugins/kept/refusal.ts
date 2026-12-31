import type { Refusal } from "../next/types";
import type { Reason } from "../saying";

export interface Theirs {
  readonly message: string;
  readonly data?: unknown;
}

// What Tisty knows of a refusal. The words the plugin gets with it are made as it leaves, and the reason never leaves.
export interface Told {
  readonly data?: object | undefined;
  readonly theirs?: Theirs | undefined;
  readonly reason?: Reason | undefined;
  /** When the plugin failed at what it was asked for a refusal Tisty gave it meanwhile: that one, in Tisty's words. */
  readonly said?: string | undefined;
}

export class BridgeRefusal extends Error {
  readonly code: Refusal;
  readonly data?: object;
  readonly theirs?: Theirs;
  readonly reason?: Reason;
  readonly said?: string;

  constructor(code: Refusal, told: Told = {}) {
    super(code);
    this.code = code;
    if (told.data !== undefined) this.data = told.data;
    if (told.theirs !== undefined) this.theirs = told.theirs;
    if (told.reason !== undefined) this.reason = told.reason;
    if (told.said !== undefined) this.said = told.said;
  }
}
