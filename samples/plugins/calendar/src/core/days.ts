import type { TaskCard } from "tisty-api";

const DAY_MS = 86_400_000;
const two = (part: number) => String(part).padStart(2, "0");
// A day alone has no zone: counted in UTC, none is ever an hour short.
const at = (day: string) => Date.parse(`${day}T00:00:00Z`);

/** The day it is here, as Tisty writes it. */
export const dayOf = (now: Date): string =>
  `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;

export const plus = (day: string, days: number): string =>
  new Date(at(day) + days * DAY_MS).toISOString().slice(0, 10);

/** When a task is for: its day, or else the day it is due by. */
export const whenOf = ({ day, deadline }: Pick<TaskCard, "day" | "deadline">): string | null =>
  day ?? deadline;

/** The same hour on another day. */
export const movedTo = (when: string, day: string): string => day + when.slice(10);

export const firstOf = (day: string): string => `${day.slice(0, 7)}-01`;

export const nextMonth = (day: string): string => firstOf(plus(firstOf(day), 31));
export const lastMonth = (day: string): string => firstOf(plus(firstOf(day), -1));

/** The weeks that hold a month, whole. `weekStart` is 0 for Sunday. */
export function daysAround(day: string, weekStart: number): string[] {
  const first = firstOf(day);
  const before = (new Date(at(first)).getUTCDay() - weekStart + 7) % 7;
  const month = Math.round((at(nextMonth(day)) - at(first)) / DAY_MS);
  const cells = Math.ceil((before + month) / 7) * 7;
  return Array.from({ length: cells }, (_, cell) => plus(first, cell - before));
}
