import type { Outcome } from "tisty-api";
import { call, Refused } from "../../sdk/bridge.ts";

/** Whether the conversation is already kept as a document. Without the permission, it is not. */
export async function isSaved(talk: string): Promise<boolean> {
  try {
    return (await call("mirror.list", { of: { talk } })).items.length > 0;
  } catch (error) {
    if (error instanceof Refused && error.why === "denied") return false;
    throw error;
  }
}

/** Keeps the conversation as a document that follows it. The person chooses the folder, and the plugin never learns which. */
export async function save(talk: string): Promise<Outcome> {
  const mirrors = [{ from: { things: [{ talk }] }, way: "in" }] as const;
  return (await call("mirror.set", { mirrors })).answer;
}
