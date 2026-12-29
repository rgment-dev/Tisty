// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
export interface ClockRangArgs {
  /** Which one, as clock.set named it. */
  readonly alarm: string;
  /** When it was for, in the person's own time. */
  readonly at: string;
  /**
   * Whether it comes over a minute after its time: Tisty was closed, or the computer slept. However
   * many passed, it comes once.
   */
  readonly late: boolean;
}

export interface ClockSetArgs {
  /**
   * What the plugin calls it, as the person reads it in Settings. Asked for again, it takes the
   * place of the one before.
   */
  readonly alarm: string;
  /** When to wake, or null to stop. */
  readonly when: ClockWhen | null;
}

/** How often to wake. */
export interface ClockEvery {
  /** How many of them go by each time. */
  readonly count: number;
  /** Of what. */
  readonly unit: ClockUnit;
}

/** A length of time. */
export type ClockUnit =
  /** A minute. */
  | "minute"
  /** An hour. */
  | "hour"
  /** A day, whatever the clocks do that night. */
  | "day"
  /** A week. */
  | "week"
  /** A month. One with no such day takes its last. */
  | "month";

/** When to wake. */
export interface ClockWhen {
  /** When, in the person's own time, as 2026-12-21T09:30. A day alone is its first minute. */
  readonly at: string;
  /** How often from then on. Left out, once. */
  readonly every?: ClockEvery;
}
