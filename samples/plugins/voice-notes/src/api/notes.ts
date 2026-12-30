import { call, Refused, unminded } from "../../sdk/bridge.ts";
import { before, type Day, writtenOn } from "../core/days.ts";

const WEEK = 7;

/** Each day as Tisty draws it, sound and all, by the name of its entry. Null when the notes changed meanwhile. */
export async function drawn(
  id: string,
  print: string,
  days: readonly Day[],
): Promise<Map<string, string> | null> {
  const entries = days.map(({ entry }) => entry);
  const html = new Map<string, string>();
  let after: string | null = entries.length > 0 ? "" : null;
  try {
    while (after !== null) {
      const asked = { id, print, entries };
      const page: Awaited<ReturnType<typeof draw>> = await draw(after, asked);
      for (const one of page.items) html.set(one.entry, (html.get(one.entry) ?? "") + one.html);
      after = page.next;
    }
    return html;
  } catch (error) {
    if (error instanceof Refused && error.why === "changed") return null;
    throw error;
  }
}

const draw = (after: string, asked: { id: string; print: string; entries: string[] }) =>
  call("docs.draw", after === "" ? asked : { ...asked, after });

export const openLink = (id: string, print: string, link: number): void =>
  unminded(call("docs.openLink", { id, print, link }));

/** On how many days of the last week something was written, or null without the permission to know. */
export async function daysOfWeek(doc: string, today: string): Promise<number | null> {
  try {
    const { days } = await call("activity.get", { of: { doc }, from: before(today, WEEK - 1) });
    return writtenOn(days);
  } catch (error) {
    if (error instanceof Refused && error.why === "denied") return null;
    throw error;
  }
}
