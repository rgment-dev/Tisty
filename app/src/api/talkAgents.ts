import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { t, type Word } from "../locales";

/** Where a conversation may write: a new empty folder, always the same one, or the one the person says each time. */
export type Works = "apart" | "asks" | { in: string };

export interface Limits {
  /** Minutes with nobody saying anything. */
  rests: number;
  /** Minutes for one answer. */
  answers: number;
  /** Messages a day that a plugin sends on its own. */
  alone: number;
}

export interface Said {
  name: string;
  command: string;
  args: string[];
  works: Works;
  limits: Limits;
  plugins: string[];
  on: boolean;
}

export interface TalkAgent extends Said {
  id: string;
  /** The file that would run now, or none when there is none by that name. */
  program: string | null;
  /** Null until it is tried as it is now. */
  asks: boolean | null;
}

export interface TalkAgents {
  /** Whether any can be opened on this version of the system. */
  here: boolean;
  on: boolean;
  agents: TalkAgent[];
}

export interface Tried {
  program: string;
  name: string | null;
  word: "unsure" | "signed-out" | "not-started";
  asks: boolean;
  images: boolean;
  resumes: boolean;
}

export type Field = "name" | "command" | "args" | "works" | "limits";

const WRONG: Record<Field, Word> = {
  name: "talkAgentWrongName",
  command: "talkAgentWrongCommand",
  args: "talkAgentWrongArgs",
  works: "talkAgentWrongFolder",
  limits: "talkAgentWrongLimits",
};
const REFUSED: Record<string, Word> = {
  missing: "pluginTalkLacking",
  "not-running": "pluginTalkNotStarted",
  full: "talkAgentsFull",
  unreadable: "talkAgentsUnreadable",
};

/** What Tisty would not do with one, said by itself: these answer as the calls of a plugin do, and not as the rest of the window. */
export class TalkAgentRefused extends Error {
  readonly field: Field | undefined;
  private readonly word: Word;

  constructor(problem: unknown) {
    const { message = "", data } = (problem ?? {}) as {
      message?: string;
      data?: { field?: string };
    };
    super(message);
    const at = data?.field;
    this.field = at && at in WRONG ? (at as Field) : undefined;
    this.word = this.field ? WRONG[this.field] : (REFUSED[message] ?? "talkAgentsFailed");
  }

  static at(field: Field): TalkAgentRefused {
    return new TalkAgentRefused({ message: "invalid", data: { field } });
  }

  saidIn(): string {
    return t(this.word);
  }
}

const asked = <T>(cmd: string, args?: Record<string, unknown>): Promise<T> =>
  invoke<T>(cmd, args).catch((problem: unknown) => {
    throw new TalkAgentRefused(problem);
  });

/** The folder the person chooses for one to work in, or null when they choose none. */
export const talkAgentFolder = async (): Promise<string | null> => {
  const at = await open({ directory: true });
  return typeof at === "string" ? at : null;
};

export const talkAgents = (): Promise<TalkAgents> => asked("talk_agents");
export const talkAgentsOn = (on: boolean): Promise<void> => asked("talk_agents_on", { on });
export const talkAgentOn = (id: string, on: boolean): Promise<void> =>
  asked("talk_agent_on", { id, on });
export const talkAgentKeep = (id: string | null, said: Said): Promise<TalkAgent> =>
  asked("talk_agent_keep", { id, said });
export const talkAgentRemove = (id: string): Promise<void> => asked("talk_agent_remove", { id });
export const talkAgentTry = (said: Said): Promise<Tried> => asked("talk_agent_try", { said });
