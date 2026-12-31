import type { Outcome, VersionCard } from "tisty-api";
import { call } from "../../sdk/bridge.ts";

/** The latest versions of a document, newest first. */
export const versionsOf = async (doc: string): Promise<readonly VersionCard[]> =>
  (await call("history.list", { of: { doc } })).items;

/** Proposes to go back to one. Tisty shows how it differs, and the person decides. */
export const goBack = async ({ of }: VersionCard): Promise<Outcome> =>
  (await call("history.restore", { of })).answer;
