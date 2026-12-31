import type { HandAt } from "../../api/plugins";
import type { Press } from "../gesture";

// Why a call is let go when its page is, against one that took too long.
export const PAGE_GONE = "page gone";

export type Waiting = <T>(asked: Promise<T>) => Promise<T>;

export interface Method {
  permission: string;
  beside?: readonly string[];
  free?: true;
  // Waits on the person, so no clock runs: it ends when they answer or the bridge stops.
  patient?: true;
  // Calls of one line run one at a time, in the order they were sent; the clock of each starts at its turn.
  line?: string | undefined;
  // Written however long it takes: a page told it failed, when it lands later, would write it twice.
  lasting?: true;
  // Held until there is room for it, where any other past the most at once is told busy.
  waits?: true;
  longestAnswer?: number;
  /** How long it may take, when its work is longer than any other call's. */
  within?: number;
  // Aborted when the call runs out of time or the bridge stops, so the work behind it can stop too. What is run
  // through `waiting` holds the clock of whatever Tisty awaits from the plugin: only a question on screen does.
  run(args: unknown, signal?: AbortSignal, waiting?: Waiting, hand?: Typed): Promise<unknown>;
  // Asked for as the call comes in, since a line may hold it past the while a gesture lasts.
  hand?(args: unknown): Typed;
  reach?(args: unknown): string | undefined;
}

/** What the person did behind a write, and where. */
export type Typed = Promise<(Press & HandAt) | undefined>;

export type Methods = Readonly<Record<string, Method>>;

/** Turns what Rust answered to a call into what the plugin gets. */
export type Finishes = (
  plugin: string,
  name: string,
  value: unknown,
  args: unknown,
) => Promise<unknown>;

export const LONGEST_BOUNDED_IN_RUST = 32_000_000;
