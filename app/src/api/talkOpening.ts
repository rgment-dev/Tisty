import { invoke } from "@tauri-apps/api/core";
import { t, type Word } from "../locales";
import type { TalkOpened } from "../plugins/next/types";
import type { Works } from "./talkAgents";

/** One the plugin may open, with the very program that would run and what it is told as it starts. */
export interface TalkChoice {
  readonly agent: string;
  readonly name: string;
  readonly program: string;
  readonly args: readonly string[];
  readonly works: Works;
  /** Whether it was seen to ask before it acts, started as it is now. */
  readonly asks: boolean;
}

export interface TalkAbout {
  readonly kind: "doc" | "task" | "folder";
  readonly title: string;
}

/** What Tisty would open, for the person to read. The yes names its ticket, which answers once. */
export interface TalkLooked {
  readonly ticket: string;
  readonly agents: readonly TalkChoice[];
  readonly about: TalkAbout | null;
  /** Whether it goes on with an earlier one. */
  readonly again: boolean;
}

const WHY: Record<string, Word> = {
  busy: "talkOpenBusy",
  full: "talkOpenFull",
  changed: "talkOpenChanged",
  missing: "talkOpenMissing",
  "not-running": "pluginTalkNotStarted",
  unfit: "pluginTalkSignedOut",
};

/** Why it was not opened, in the person's words. */
export class TalkNotOpened extends Error {
  /** As Tisty refused it, for the plugin. */
  readonly refusal: unknown;

  constructor(problem: unknown) {
    super((problem as { message?: string } | null)?.message ?? "failed");
    this.refusal = problem;
  }

  saidIn(): string {
    return t(WHY[this.message] ?? "talkAgentsFailed");
  }
}

export const talkLook = (id: string, args: unknown): Promise<TalkLooked> =>
  invoke("plugin_talk_look", { id, args });

export const talkYes = (
  id: string,
  ticket: string,
  agent: string,
  folder: string | null,
): Promise<TalkOpened> =>
  invoke<TalkOpened>("plugin_talk_yes", { id, ticket, agent, folder }).catch((problem: unknown) => {
    throw new TalkNotOpened(problem);
  });
