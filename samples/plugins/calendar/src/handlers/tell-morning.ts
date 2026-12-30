import { openTasks, tellOfDay } from "../api/tasks.ts";
import { dayOf, whenOf } from "../core/days.ts";
import type { Words } from "../words/index.ts";

/** Tells how many tasks the day has. A day with none is left in peace. */
export async function tellMorning(words: Words): Promise<void> {
  const today = dayOf(new Date());
  const tasks = (await openTasks()).filter((one) => whenOf(one)?.startsWith(today));
  if (tasks.length > 0) await tellOfDay(words.today(tasks.length));
}
