import type { Outcome } from "tisty-api";
import { call, unminded } from "../../sdk/bridge.ts";

const MIRROR = "conversations";

/** Has the person choose the folder, or say where one they had is on this computer. */
export async function chooseFolder(again: string | null): Promise<void> {
  const asked = { kind: "folder", uses: ["in"], endings: ["jsonl"] } as const;
  await call("places.ask", again === null ? asked : { ...asked, place: again });
}

/** Brings each file as a document, from now on. The person says in which folder of Tisty, which the plugin never knows. */
export async function bring(place: string): Promise<Outcome> {
  const mirror = {
    mirror: MIRROR,
    from: { things: [{ place }] },
    way: "in",
    shaped: true,
    cut: { lines: true },
  } as const;
  return (await call("mirror.set", { mirrors: [mirror] })).answer;
}

/** Stops it. The documents stay. */
export const stop = () => call("mirror.drop", { mirror: MIRROR });

export const openDoc = (id: string): void => unminded(call("ui.open", { kind: "doc", id }));
