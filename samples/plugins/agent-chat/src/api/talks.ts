import type { Opened } from "tisty-api";
import { call } from "../../sdk/bridge.ts";

/** Opens a new conversation, or goes on with one. Null when the person says no. */
export async function openTalk(resume?: string): Promise<string | null> {
  const asked = resume === undefined ? {} : { resume: { talk: resume } };
  return (await call("talks.open", asked)).talk;
}

/** Puts words in the field of Tisty, where the person changes, sends or deletes them. */
export const fill = (talk: string, text: string): Promise<Opened> =>
  call("talks.fill", { talk, text });

export const choose = (talk: string, option: string, value: string): Promise<Opened> =>
  call("talks.set", { talk, option, value });

export const stop = (talk: string): Promise<Opened> => call("talks.stop", { talk });

export const close = (talk: string): Promise<Opened> => call("talks.close", { talk });

export const handOff = (talk: string): Promise<Opened> => call("talks.handOff", { talk });
