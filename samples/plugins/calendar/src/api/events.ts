import type { FileEvent, FileRead } from "tisty-api";
import { call } from "../../sdk/bridge.ts";

/** The events of the calendar file the person chooses, for as long as the page is open. Null when they choose none. */
export async function chooseEvents(): Promise<FileEvent[] | null> {
  const { items } = await call("places.ask", {
    kind: "files",
    uses: ["read"],
    once: true,
    endings: ["ics"],
  });
  if (items.length === 0) return null;
  const events: FileEvent[] = [];
  for (const { place } of items) {
    let after: string | null = null;
    do {
      const asked = { of: { place }, form: "events" } as const;
      const page: FileRead = await call("files.read", after === null ? asked : { ...asked, after });
      if (page.content.form === "events") events.push(...page.content.items);
      after = page.next;
    } while (after !== null);
  }
  return events;
}
