// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { Outcome, Thing } from "./shared";

export type TalksCheckArgs = Record<string, never>;

export interface TalksCloseArgs {
  /** The conversation. */
  readonly talk: string;
}

export interface TalksFillArgs {
  /** The conversation. */
  readonly talk: string;
  /** The words to put in the field. */
  readonly text: string;
  /** What goes with them. Each shows in the field, and the person may take it off. */
  readonly things?: readonly Thing[];
}

export interface TalksGetArgs {
  /** The conversation. */
  readonly talk: string;
  /** What next said, for the part that follows. */
  readonly after?: string;
}

export interface TalksHandOffArgs {
  /**
   * The agent, as talks.check names it. Left out, the person picks among those that take hand-off.
   */
  readonly agent?: string;
  /**
   * What to leave written in the terminal, on one line. It is never sent: the person does it, or
   * not.
   */
  readonly firstLine?: string;
  /** What it is about: a document, a task or a folder. Left out, nothing of Tisty. */
  readonly of?: Thing;
}

export interface TalksListArgs {
  /** What next said, for the page that follows. */
  readonly after?: string;
}

export interface TalksOpenArgs {
  /** The agent, as talks.check names it. Left out, the person picks. */
  readonly agent?: string;
  /** What it is about: a document, a task or a folder. Left out, nothing of Tisty. */
  readonly of?: Thing;
  /** The place it may write in, as places.list names it. Left out, an empty folder of Tisty's. */
  readonly place?: string;
  /**
   * An earlier conversation to go on with, or the document that came out of one. Left out, a new
   * one.
   */
  readonly resume?: Thing;
}

export interface TalksSendArgs {
  /** The conversation. */
  readonly talk: string;
  /** The message. */
  readonly text: string;
  /** What goes with it. */
  readonly things?: readonly Thing[];
}

export interface TalksSetArgs {
  /** Which option, as talks.get names it. */
  readonly option: string;
  /** The conversation. */
  readonly talk: string;
  /** What it is to be, one of its values. */
  readonly value: string;
}

export interface TalksStopArgs {
  /** The conversation. */
  readonly talk: string;
}

/** Whether an agent can be talked with now. */
export type AgentReady =
  /** It can. */
  | "ready"
  /**
   * The person has to sign in to it first, in its own program: Tisty signs in to nothing. said
   * tells how.
   */
  | "signed-out"
  /** Something it needs is not on this computer. said tells what. */
  | "lacking"
  /** Nobody knows until a conversation begins. */
  | "unsure";

/** What an agent takes. */
export type AgentTakes =
  /** To go on with an earlier conversation. */
  | "resume"
  /** To be opened in the terminal. */
  | "hand-off"
  /** Images. */
  | "images";

/** One page of a list that can be read to its end. */
export interface ListOfTalkAgent {
  /** What this page holds. */
  readonly items: readonly TalkAgent[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfTalkCard {
  /** What this page holds. */
  readonly items: readonly TalkCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** An agent the person added to Tisty and lets the plugin talk with. */
export interface TalkAgent {
  /** Its name for talks.open. */
  readonly agent: string;
  /**
   * Whether Tisty could tell that it asks before it does something. Without it, talks.send is
   * refused.
   */
  readonly asks: boolean;
  /** What it is called. */
  readonly name: string;
  /** Whether it can be talked with now. */
  readonly ready: AgentReady;
  /** How it stands, in the person's language. */
  readonly said: string;
  /** What it takes. */
  readonly takes: readonly AgentTakes[];
}

/** A conversation. */
export interface TalkCard {
  /** What the agent is called. */
  readonly agent: string;
  /**
   * Whether Tisty can tell, now, that the agent asks before it does something. Without it,
   * talks.send is refused.
   */
  readonly asks: boolean;
  /** When something was last said, in UTC. */
  readonly at: string;
  /** What it is about in Tisty, or null. */
  readonly of: Thing | null;
  /** Whether it can be gone on with once closed. */
  readonly resumes: boolean;
  /** What it is doing. */
  readonly state: TalkState;
  /** Its name for the other calls. */
  readonly talk: string;
  /** What it is about, in a few words, or null. */
  readonly title: string | null;
}

/** One thing an option may be. */
export interface TalkChoice {
  /** What it is called. */
  readonly title: string;
  /** What talks.set takes. */
  readonly value: string;
}

/** One file a tool changed. */
export interface TalkDiff {
  /** What it says now. */
  readonly now: string;
  /** Where, as the agent says it. */
  readonly path: string;
  /** What it said, or null when it is new. */
  readonly was: string | null;
}

/** What came of opening a conversation. */
export interface TalkOpened {
  /** How it ended. */
  readonly answer: Outcome;
  /** The conversation, or null when they said no. */
  readonly talk: string | null;
}

/** Something the agent lets the person choose, as its model. */
export interface TalkOption {
  /** Its name for talks.set. */
  readonly option: string;
  /** What it is called. */
  readonly title: string;
  /** What it is now. */
  readonly value: string;
  /** What it may be. */
  readonly values: readonly TalkChoice[];
}

/**
 * One piece of a conversation. A piece Tisty learns to tell apart later comes with another kind.
 */
export type TalkPiece =
  /** What the person or the plugin sent. */
  | {
      /** Its id, the same each time. */
      readonly id: string;
      readonly kind: "sent";
      /** Whether the plugin sent it with talks.send. */
      readonly mine: boolean;
      /** The words. */
      readonly text: string;
      /** How many things went with it. */
      readonly things: number;
      readonly diffs?: never;
      readonly does?: never;
      readonly output?: never;
      readonly paths?: never;
      readonly step?: never;
      readonly title?: never;
      readonly steps?: never;
      readonly size?: never;
      readonly used?: never;
      readonly name?: never;
    }
  /**
   * What was sent on an earlier day. The agent does not say whether the person or a plugin sent it.
   */
  | {
      /** Its id, the same each time. */
      readonly id: string;
      readonly kind: "earlier";
      /** The words. */
      readonly text: string;
      readonly mine?: never;
      readonly things?: never;
      readonly diffs?: never;
      readonly does?: never;
      readonly output?: never;
      readonly paths?: never;
      readonly step?: never;
      readonly title?: never;
      readonly steps?: never;
      readonly size?: never;
      readonly used?: never;
      readonly name?: never;
    }
  /** What the agent said. */
  | {
      /** Its id, the same each time. */
      readonly id: string;
      readonly kind: "said";
      /** The words, in Markdown. */
      readonly text: string;
      readonly mine?: never;
      readonly things?: never;
      readonly diffs?: never;
      readonly does?: never;
      readonly output?: never;
      readonly paths?: never;
      readonly step?: never;
      readonly title?: never;
      readonly steps?: never;
      readonly size?: never;
      readonly used?: never;
      readonly name?: never;
    }
  /** What the agent thought. */
  | {
      /** Its id, the same each time. */
      readonly id: string;
      readonly kind: "thought";
      /** The words, in Markdown. */
      readonly text: string;
      readonly mine?: never;
      readonly things?: never;
      readonly diffs?: never;
      readonly does?: never;
      readonly output?: never;
      readonly paths?: never;
      readonly step?: never;
      readonly title?: never;
      readonly steps?: never;
      readonly size?: never;
      readonly used?: never;
      readonly name?: never;
    }
  /** Something the agent did. */
  | {
      /** What it changed. */
      readonly diffs: readonly TalkDiff[];
      /** What it does. */
      readonly does: ToolDoes;
      /** Its id, the same each time. */
      readonly id: string;
      readonly kind: "tool";
      /** What came out of it, or null. */
      readonly output: string | null;
      /** Where, as the agent says it. */
      readonly paths: readonly string[];
      /** How it stands. */
      readonly step: TalkStep;
      /** What it is, in the words of the agent. */
      readonly title: string;
      readonly mine?: never;
      readonly text?: never;
      readonly things?: never;
      readonly steps?: never;
      readonly size?: never;
      readonly used?: never;
      readonly name?: never;
    }
  /** What the agent means to do. */
  | {
      /** Its id, the same each time. */
      readonly id: string;
      readonly kind: "plan";
      /** Each step. */
      readonly steps: readonly TalkPlan[];
      readonly mine?: never;
      readonly text?: never;
      readonly things?: never;
      readonly diffs?: never;
      readonly does?: never;
      readonly output?: never;
      readonly paths?: never;
      readonly step?: never;
      readonly title?: never;
      readonly size?: never;
      readonly used?: never;
      readonly name?: never;
    }
  /** How much of what it can hold is taken. */
  | {
      /** Its id, the same each time. */
      readonly id: string;
      readonly kind: "usage";
      /** How many fit. */
      readonly size: number;
      /** How many tokens are taken. */
      readonly used: number;
      readonly mine?: never;
      readonly text?: never;
      readonly things?: never;
      readonly diffs?: never;
      readonly does?: never;
      readonly output?: never;
      readonly paths?: never;
      readonly step?: never;
      readonly title?: never;
      readonly steps?: never;
      readonly name?: never;
    }
  /** A command the agent offers. */
  | {
      /** Its id, the same each time. */
      readonly id: string;
      readonly kind: "command";
      /** Its name. */
      readonly name: string;
      /** What it does. */
      readonly text: string;
      readonly mine?: never;
      readonly things?: never;
      readonly diffs?: never;
      readonly does?: never;
      readonly output?: never;
      readonly paths?: never;
      readonly step?: never;
      readonly title?: never;
      readonly steps?: never;
      readonly size?: never;
      readonly used?: never;
    }
  /** Something Tisty tells of the conversation. */
  | {
      /** Its id, the same each time. */
      readonly id: string;
      readonly kind: "notice";
      /** The words, in the person's language. */
      readonly text: string;
      readonly mine?: never;
      readonly things?: never;
      readonly diffs?: never;
      readonly does?: never;
      readonly output?: never;
      readonly paths?: never;
      readonly step?: never;
      readonly title?: never;
      readonly steps?: never;
      readonly size?: never;
      readonly used?: never;
      readonly name?: never;
    }
  /** Something Tisty does not know what it is. */
  | {
      /** Its id, the same each time. */
      readonly id: string;
      readonly kind: "unknown";
      readonly mine?: never;
      readonly text?: never;
      readonly things?: never;
      readonly diffs?: never;
      readonly does?: never;
      readonly output?: never;
      readonly paths?: never;
      readonly step?: never;
      readonly title?: never;
      readonly steps?: never;
      readonly size?: never;
      readonly used?: never;
      readonly name?: never;
    };

/** One step of the plan of the agent. */
export interface TalkPlan {
  /** How it stands. */
  readonly step: TalkStep;
  /** What it is. */
  readonly text: string;
}

/** What was said in a conversation. */
export interface TalkRead {
  /**
   * Whether Tisty can tell, now, that the agent asks before it does something. It may stop doing so
   * midway.
   */
  readonly asks: boolean;
  /**
   * Each piece, in order. One that comes again with the same id takes the place of the one before.
   */
  readonly items: readonly TalkPiece[];
  /** What to send back as after for the part that follows, or null when this is the last. */
  readonly next: string | null;
  /** What can be chosen now. */
  readonly options: readonly TalkOption[];
  /** What it is doing. */
  readonly state: TalkState;
  /** The conversation. */
  readonly talk: string;
  /**
   * How many passwords or keys are covered in it: those Tisty recognizes, never one written in
   * another way.
   */
  readonly veiled: number;
}

/** What a conversation is doing. */
export type TalkState =
  /** The agent is at work. */
  | "working"
  /** The agent waits for the person to answer something in Tisty. */
  | "asking"
  /** It waits for the next message. */
  | "resting"
  /** It is closed. */
  | "closed";

/** How something the agent began stands. */
export type TalkStep =
  /** Not begun. */
  | "pending"
  /** Under way. */
  | "running"
  /** Done. */
  | "done"
  /** It failed, or the person said no. */
  | "failed";

/** What a tool of the agent does. */
export type ToolDoes =
  /** Reads something. */
  | "read"
  /** Changes something. */
  | "change"
  /** Deletes something. */
  | "delete"
  /** Moves something. */
  | "move"
  /** Runs something. */
  | "run"
  /** Looks for something. */
  | "search"
  /** Something else. */
  | "other";
