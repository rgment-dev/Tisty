import type { Lacks } from "tisty-api";
import type { LeftOff } from "../../api/pluginOpened";
import type { Hand } from "./gesture";
import type { Grants } from "./grants";
import type { Methods } from "./method";
import type { BridgeRefusal } from "./refusal";
import { LIMITS } from "./served";

export const CALL_TIMEOUT_MS = 10_000;
export const MOST_PENDING = LIMITS.callsAtOnce;

// What a plugin fails at, as Rust's health counts it: never what Tisty refused it.
export type Fault = "silent" | "unreadable" | "flooded" | "navigated";

export interface Wiring {
  methods: Methods;
  grants: Grants;
  off?: readonly LeftOff[];
  // Whether the person is at it now, only to tell them what a call of theirs lacks.
  acting?: () => boolean;
  // The person went to give a permission because the page asked for it.
  onPermission?: (permission: string) => void;
  // Whether the person already left the page, which may stay a moment more to say its last words.
  away?: () => boolean;
  hand?: Hand;
  onActed?: (walking?: boolean) => void;
  onMoved?: () => void;
  // Each call of a line as it gets in line, long before its turn.
  onLined?: (work: Promise<unknown>, method: string, args: unknown) => void;
  // What Tisty answered to a call that holds words, before the page hears it.
  onHeld?: (method: string, args: unknown, value: unknown) => Promise<unknown>;
  // That it refused to hold them, before the page hears it.
  onUnheld?: (method: string, args: unknown) => Promise<unknown>;
  // Whether what lasts has no more room, counted beyond this bridge.
  full?: () => boolean;
  onLacking?: (method: string, args: unknown, lacks: Lacks, acting: boolean) => void;
  timeoutMs?: number;
  turnMs?: number;
  mostOwedMs?: number;
  mostPending?: number;
  mostPerSecond?: number;
  // With the fault when the plugin broke the bridge; without one when the window let it go.
  onStopped?: (fault?: Fault) => void;
}

export interface Bridge {
  // `onLate` hears that the answer came once its time had run out, with why when it was an error. `longest` is the most of the call and of its answer.
  call(
    method: string,
    args?: unknown,
    withinMs?: number,
    onLate?: (why?: BridgeRefusal) => void,
    longest?: number,
  ): Promise<unknown>;
  /** What the page had already asked to write is still written. */
  stop(fault?: Fault): void;
  readonly stopped: boolean;
  // Whether the plugin ever sent a message: only one that talks to Tisty is expected to answer it.
  readonly heard: boolean;
  // When a call of the page was last under way, as `performance.now()` says it: now, while one is.
  readonly usedAt: number;
}

export function ungranted(permission: string, off: readonly LeftOff[] = []): Lacks {
  const left = off.find((one) => one.id === permission);
  if (!left) return { by: "person", permission, ask: "never" };
  return { by: "person", permission, ask: left.unasked ? "now" : "settings" };
}
