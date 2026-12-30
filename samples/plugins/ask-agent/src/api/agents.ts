import type { TalkRead } from "tisty-api";
import { call } from "../../sdk/bridge.ts";
import { watch } from "../../sdk/live.ts";

/** Opens a conversation. It names no agent, so the person chooses one of theirs. Null when they say no. */
export const openTalk = async (): Promise<string | null> => (await call("talks.open", {})).talk;

/** Puts the question in the field of Tisty, where the person changes it, sends it or deletes it. */
export const ask = (talk: string, text: string) => call("talks.fill", { talk, text });

/** Hears the conversation as it goes, always whole, and null when it can no longer be read. */
export const follow = (talk: string, hear: (read: TalkRead | null) => void) =>
  watch("talks.get", { talk }, hear);

export const endTalk = (talk: string) => call("talks.close", { talk });
