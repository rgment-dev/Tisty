// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
export type ClockListArgs = Record<string, never>;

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

/** An alarm of the plugin. */
export interface ClockAlarm {
  /** Which one, as clock.set named it. */
  readonly alarm: string;
  /** How often it wakes the plugin, or null for once. */
  readonly every: ClockEvery | null;
  /** When it wakes it next, in the person's own time, as 2026-12-21T09:30. Null while it is off. */
  readonly next: string | null;
  /** Whether the person turned it off in Settings. Only they turn it on again. */
  readonly off: boolean;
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

/** One page of a list that can be read to its end. */
export interface ListOfClockAlarm {
  /** What this page holds. */
  readonly items: readonly ClockAlarm[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}
