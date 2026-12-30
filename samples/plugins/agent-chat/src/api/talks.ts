import type { Opened, TalksOpenArgs } from "tisty-api";
import { call, Refused } from "../../sdk/bridge.ts";

/** Opens a conversation: a new one, about something of Tisty or not, or an earlier one. Null when the person says no. */
export const openTalk = async (asked: TalksOpenArgs): Promise<string | null> =>
  (await call("talks.open", asked)).talk;

/** Shows the view beside what the person has open. Without leave to, the conversation waits in the view. */
export async function showBeside(): Promise<void> {
  try {
    await call("ui.open", { kind: "view", id: "chat", beside: true });
  } catch (error) {
    if (!(error instanceof Refused)) throw error;
  }
}

/** Puts words in the field of Tisty, where the person changes, sends or deletes them. */
export const fill = (talk: string, text: string): Promise<Opened> =>
  call("talks.fill", { talk, text });

export const choose = (talk: string, option: string, value: string): Promise<Opened> =>
  call("talks.set", { talk, option, value });

export const stop = (talk: string): Promise<Opened> => call("talks.stop", { talk });

export const close = (talk: string): Promise<Opened> => call("talks.close", { talk });
