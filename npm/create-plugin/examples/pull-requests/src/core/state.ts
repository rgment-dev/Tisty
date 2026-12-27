/** What went wrong. With `settings`, `token` and `missing`, only the person can mend it. */
export type Trouble = "settings" | "token" | "missing" | "limit" | "offline" | "odd" | "denied";

export interface Outcome {
  /** How many pull requests have the label. */
  readonly found?: number;
  /** Whether some of them are still waiting for their task. */
  readonly isPartial?: boolean;
  readonly trouble?: Trouble;
  /** Tisty's own words for the trouble, when it was Tisty that refused. */
  readonly said?: string;
  /** How long GitHub asked to wait. */
  readonly waitMs?: number;
}

/** How the last check went, and when the next one is. */
export interface State {
  readonly at: number;
  /** Null when it waits for the person. */
  readonly next: number | null;
  readonly found: number;
  readonly trouble: Trouble | null;
  readonly said: string | null;
}

const MINUTE = 60_000;
export const EVERY = 15 * MINUTE;
const LIMITED = 60 * MINUTE;

const FOR_THE_PERSON: ReadonlySet<Trouble> = new Set(["settings", "token", "missing"]);

function waitAfter({ trouble, isPartial, waitMs }: Outcome): number | null {
  if (trouble && FOR_THE_PERSON.has(trouble)) return null;
  if (trouble === "limit") return waitMs ?? LIMITED;
  return isPartial ? MINUTE : EVERY;
}

export function stateAfter(outcome: Outcome, now: number): State {
  const wait = waitAfter(outcome);
  return {
    at: now,
    next: wait === null ? null : now + wait,
    found: outcome.found ?? 0,
    trouble: outcome.trouble ?? null,
    said: outcome.said ?? null,
  };
}

/** Whether to ask GitHub now. The person may ask sooner, but not while GitHub said to wait. */
export function isDue(state: State | null, now: number, isAsked: boolean): boolean {
  // One from the future was kept before the clock was set back.
  if (state === null || state.at > now) return true;
  if (isAsked && state.trouble !== "limit") return true;
  return state.next !== null && state.next <= now;
}
