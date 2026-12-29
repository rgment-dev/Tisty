import type { Outcome, Thing, VersionCard } from "tisty-api";
import { call, Refused } from "../../sdk/bridge.ts";

/** The latest versions of a recipe, or none without the permission to read them. */
export async function versionsOf(doc: string): Promise<readonly VersionCard[]> {
  try {
    return (await call("history.list", { of: { doc } })).items;
  } catch (error) {
    if (error instanceof Refused && error.why === "denied") return [];
    throw error;
  }
}

export const keepVersion = async (doc: string): Promise<void> => {
  await call("history.keep", { of: { doc } });
};

/** Shows the person how that version differs, and they decide. */
export const goBackTo = async (version: Thing): Promise<Outcome> =>
  (await call("history.restore", { of: version })).answer;
