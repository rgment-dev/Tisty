import type { Reason } from "./saying";
import { NUMBERS } from "./served";
import type { Refusal } from "./types";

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

const isRefusal = (word: unknown): word is Refusal =>
  typeof word === "string" && Object.prototype.hasOwnProperty.call(NUMBERS, word);

type Said = { code: number; message: unknown; data?: object; reason?: Reason };

const isSaid = (error: unknown): error is Said =>
  typeof error === "object" && typeof (error as Said | null)?.code === "number";

export function refusalOf(error: unknown): BridgeRefusal {
  if (isRefusal(error)) return new BridgeRefusal(error);
  if (!isSaid(error) || !isRefusal(error.message)) return new BridgeRefusal("failed");
  return new BridgeRefusal(error.message, { data: error.data, reason: error.reason });
}

export function refused(error: unknown): never {
  throw refusalOf(error);
}

export const codeOf = (why: unknown) => (why as { code?: unknown } | null)?.code;

export const wasStopped = (why: unknown): boolean => codeOf(why) === "stopped";
