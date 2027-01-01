import type { Outcome } from "tisty-api";
import { call } from "../../sdk/bridge.ts";

const MIRROR = "texts";
const FOLDER = { kind: "folder", uses: ["in"] } as const;

/** One click, two questions: which folder, and whether to bring what is in it. The second is asked because the first was a yes. */
export async function bringFolder(): Promise<Outcome> {
  const { answer, items } = await call("places.ask", FOLDER);
  const chosen = items.at(-1);
  return answer === "done" && chosen ? bring(chosen.place) : answer;
}

/** Asked again with the same, it only gets the yes this computer lacks. */
export async function bring(place: string): Promise<Outcome> {
  const mirror = {
    mirror: MIRROR,
    from: { things: [{ place }] },
    way: "in",
  } as const;
  return (await call("mirror.set", { mirrors: [mirror] })).answer;
}

/** Has the person say where the folder of another computer is on this one. The mirror is the same. */
export const placeHere = (place: string) => call("places.ask", { ...FOLDER, place });

/** Stops it. The documents stay. */
export const stop = () => call("mirror.drop", { mirror: MIRROR });
