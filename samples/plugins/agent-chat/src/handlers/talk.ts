import type { CommandRunArgs } from "tisty-api";
import { openTalk, showBeside } from "../api/talks.ts";
import { askedOf } from "../core/near.ts";

/** Opens a conversation about what the menu was on, and shows it beside. Of what the plugin may not read, about nothing. */
export async function talk(asked: CommandRunArgs): Promise<void> {
  const of = askedOf(asked);
  const opened = await openTalk(of === null ? {} : { of });
  // Waited for: a command opens a view only while it runs.
  if (opened !== null) await showBeside();
}
