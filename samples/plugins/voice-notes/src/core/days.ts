import type { ActivityDay, DocEntry } from "tisty-api";

export const KIND = "voice-notes/log";
const MOST_DAYS = 20;

export interface Day {
  /** What tells it apart as the notes change, which the name of its entry does not. */
  readonly key: string;
  readonly day: string;
  readonly entry: string;
}

/** The latest days, the last one first. Two entries may be of the same day. */
export function latestOf(entries: readonly DocEntry[]): Day[] {
  const seen = new Map<string, number>();
  const days = entries.flatMap(({ day, entry }) => {
    if (day === null) return [];
    const times = (seen.get(day) ?? 0) + 1;
    seen.set(day, times);
    return [{ key: `${day} ${times}`, day, entry }];
  });
  return days.slice(-MOST_DAYS).reverse();
}

/** The day some days before another. */
export function before(day: string, days: number): string {
  const at = new Date(`${day}T00:00:00Z`);
  at.setUTCDate(at.getUTCDate() - days);
  return at.toISOString().slice(0, 10);
}

/** On how many of these days something was written. */
export const writtenOn = (days: readonly ActivityDay[]): number =>
  days.filter(({ changes }) => changes > 0).length;

/** The words with the recording under them. */
export const withSound = (words: string, cite: string): string =>
  [words.trim(), cite, ""].filter((one, at) => one !== "" || at > 0).join("\n\n");
