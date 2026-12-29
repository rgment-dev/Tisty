import type { Settled } from "tisty-api";
import { call, Refused } from "../../sdk/bridge.ts";

export interface Held {
  readonly draft: string;
  readonly text: string;
}

/** What was left without saving in a document, or null. Who may not write left nothing. */
export async function heldIn(doc: string): Promise<Held | null> {
  try {
    return (await call("drafts.get", { of: { doc } })).items.at(-1) ?? null;
  } catch (error) {
    if (error instanceof Refused && error.why === "denied") return null;
    throw error;
  }
}

/** Gives Tisty what is written so far, so closing the page loses nothing, and tells its name. */
export async function hold(
  doc: string,
  draft: string | null,
  text: string,
  print: string | null,
): Promise<string> {
  const card = await call("drafts.hold", {
    to: { of: { doc } },
    text,
    ...(draft === null ? {} : { draft }),
    ...(print === null ? {} : { print }),
  });
  return card.draft;
}

export const save = (draft: string): Promise<Settled> => call("drafts.save", { draft });

export const drop = async (draft: string): Promise<void> => {
  await call("drafts.drop", { draft });
};
