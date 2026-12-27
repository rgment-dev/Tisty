// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type { Answer, Body } from "./shapes";

/** The proposal the words of a hook came from. */
export interface HookCame {
  /** When the person approved it. */
  readonly at: string;
  /** The assistant by its name, or a plugin by its id. Null when it said none. */
  readonly via: string | null;
}

/** A WSL distribution a hook can run in. */
export interface HookDistro {
  /** Its id, as platform.listWsl gives it. */
  readonly id: string;
  /** Whether the copy that runs is still there. */
  readonly kept: boolean;
  /** Its name. */
  readonly name: string;
  /** Whether it is registered there. */
  readonly state: HookDistroState;
}

/** Whether a hook is registered in a WSL distribution. */
export type HookDistroState = "registered" | "changed" | "waiting";

/** An entry of an assistant's own file that a hook was brought from. */
export interface HookEntry {
  /** The id of the assistant. */
  readonly agent: string;
  /** The file, named as path in AgentPlace. */
  readonly path: string;
  /** How it stands. */
  readonly state: HookEntryState;
}

/** What to do with the entry a hook was brought from. */
export type HookEntryDo =
  /** Takes it out. */
  | "take"
  /** Puts it back. */
  | "return"
  /** Leaves out for good one that is out with nothing in its place. */
  | "forget";

/** How an entry a hook was brought from stands. Only one on offer can be taken out. */
export type HookEntryState =
  /** The hook is not registered yet. */
  | "waiting"
  /** It can be taken out. */
  | "offer"
  /** It is out, and Tisty's runs in its place. */
  | "taken"
  /** It is out, with nothing of Tisty's running in its place. */
  | "left-out"
  /** It changed since. */
  | "changed"
  /** The file has it more than once. */
  | "twice"
  /** It runs at another moment, or for other tools, than the hook. */
  | "other-moment"
  /** Its script changed since. */
  | "script-changed"
  /** It answers its assistant by what it prints. */
  | "speaks"
  /** It looks for files beside it. */
  | "beside"
  /** The file lies behind a link. */
  | "link";

/** When a hook runs. */
export type HookEvent =
  /** When a session starts. */
  | "start"
  /** When the person sends something. */
  | "prompt"
  /** Before the assistant uses a tool. */
  | "before-tool"
  /** After it did. */
  | "after-tool"
  /** When it finishes its turn. */
  | "stop";

/** Which hooks to list. */
export type HookKind =
  /** The ones Tisty holds. */
  | "tisty"
  /** The ones already in the files of the assistants. */
  | "found";

/** A hook, of Tisty or found in a file of an assistant. */
export type HookListed =
  /** One Tisty holds, as a document of Agents. */
  | {
      /** The ids of the assistants it is for. */
      readonly agents: readonly string[];
      /** When it runs. */
      readonly event: HookEvent;
      /** Whether it is for all the person's computers. */
      readonly everyone: boolean;
      /** The id of its document. */
      readonly id: string;
      readonly kind: "tisty";
      /** Its name, as a file. */
      readonly name: string;
      /** Whether it is registered. */
      readonly state: HookState;
      /** How many seconds it may take. */
      readonly timeoutSeconds: number;
      /** Which tools it runs around. */
      readonly tools: HookTools;
      readonly command?: never;
      readonly fits?: never;
      readonly key?: never;
      readonly matcher?: never;
      readonly unfit?: never;
      readonly warns?: never;
    }
  /** One already in the files of the assistants. */
  | {
      /** The ids of the assistants that run it. */
      readonly agents: readonly string[];
      /**
       * The command it runs, as the person wrote it but with their folder as {home}. Null when
       * Tisty knows a secret in it.
       */
      readonly command: string | null;
      /** When it runs, or null when Tisty has no such moment. */
      readonly event: HookEvent | null;
      /** What the matcher could be changed to. */
      readonly fits: readonly string[];
      /** What names it, to bring it with agents.createHook. */
      readonly key: string;
      readonly kind: "found";
      /**
       * The words that pick its tools, or null when there are none or Tisty knows a secret in them.
       */
      readonly matcher: string | null;
      /** Its name, or null when it cannot be brought. */
      readonly name: string | null;
      /** How many seconds it may take. */
      readonly timeoutSeconds: number;
      /** Which tools it runs around, or null when Tisty cannot tell. */
      readonly tools: HookTools | null;
      /** Why it cannot be brought, or null when it can. */
      readonly unfit: HookUnfit | null;
      /** What the person should know first. */
      readonly warns: readonly HookWarning[];
      readonly everyone?: never;
      readonly id?: never;
      readonly state?: never;
    };

/** A hook of Tisty, whole. */
export interface HookLook {
  /** The ids of the assistants it is for. */
  readonly agents: readonly string[];
  /** The proposal its words came from, or null. */
  readonly came: HookCame | null;
  /** The WSL distributions. Empty without platform.wsl. */
  readonly distros: readonly HookDistro[];
  /**
   * Whether the person lets AI assistants in Tisty. While it is false no hook runs, even a
   * registered one: each lets its call through.
   */
  readonly doorOpen: boolean;
  /** When it runs. */
  readonly event: HookEvent;
  /** The id of its document. */
  readonly id: string;
  /** Whether the copy that runs is still in Tisty's folder. */
  readonly kept: boolean;
  /** Its name, as a file. */
  readonly name: string;
  /** The kind of script nothing on this computer runs, as py, or null. */
  readonly needs: string | null;
  /** The entries it was brought from. */
  readonly originals: readonly HookEntry[];
  /** How it stands in each assistant. */
  readonly places: readonly HookPlace[];
  /** What it runs, or null when Tisty knows a secret in it. */
  readonly script: string | null;
  /** Whether it is registered. */
  readonly state: HookState;
  /** How many seconds it may take. */
  readonly timeoutSeconds: number;
  /** Which tools it runs around. */
  readonly tools: HookTools;
  /**
   * What names what its document says now, as the version of a meter names what ran. Null when
   * there is none.
   */
  readonly version: string | null;
}

/** What a hook of Tisty would override in an assistant. */
export interface HookOverride {
  /** The moment as the assistant names it, as PreToolUse, or null when it is the whole file. */
  readonly event: string | null;
  /** What it is. */
  readonly why: HookOverrideWhy;
}

/** What a hook of Tisty would override in an assistant. */
export type HookOverrideWhy =
  /**
   * The person has hooks for the same moment in the assistant's settings, which it stops reading
   * once its file of hooks has that moment.
   */
  | "settings"
  /**
   * The assistant still reads the person's hooks from its old file, and would stop once the new one
   * exists.
   */
  | "legacy"
  /** The person left that moment as an empty list. */
  | "emptied";

/** How a hook stands in the file of one assistant. */
export interface HookPlace {
  /** The id of the assistant. */
  readonly agent: string;
  /** Its name. */
  readonly name: string;
  /** The file, named as path in AgentPlace, or null when it has none here. */
  readonly path: string | null;
  /** The command Tisty looked for when the assistant is not installed, or null otherwise. */
  readonly sought: string | null;
  /** How it stands. */
  readonly state: HookPlaceState;
  /** Whether the assistant runs it only once the person approves it there too. */
  readonly trustedByHand: boolean;
  /** What it would override when state is would-override, or null. */
  readonly wouldOverride: HookOverride | null;
}

/** How a hook stands in the file of one assistant. */
export type HookPlaceState =
  /** It is registered in it. */
  | "there"
  /** It is not in it. */
  | "missing"
  /** It runs another Tisty. */
  | "astray"
  /** The person wrote it their own way, and Tisty leaves it as it is. */
  | "apart"
  /**
   * Tisty leaves it out, because it would override what the person has there.
   * HookPlace.wouldOverride says what.
   */
  | "would-override"
  /** Tisty could not read the file. */
  | "unread"
  /** The file is written in a way Tisty would spoil. */
  | "puzzling"
  /** The file lies behind a link, and Tisty follows none. */
  | "linked"
  /** The assistant has no such moment. */
  | "no-moment"
  /** The assistant is not on this computer. */
  | "not-installed";

/** Where a hook comes from. */
export type HookSource =
  /** It is made anew. */
  | "new"
  /** It is brought from a file of an assistant. */
  | "found";

/** Whether a hook is registered on this computer. */
export type HookState =
  /** What its document says runs here. */
  | "registered"
  /** It is not registered yet. */
  | "waiting"
  /** What was registered still runs, and its document says something newer. */
  | "changed"
  /** It has words the person has not approved, so it cannot be registered. */
  | "not-agreed"
  /** An assistant put it there, so it cannot be registered. */
  | "placed-by-agent"
  /** It is of another computer. */
  | "elsewhere"
  /** Agents does not carry it. */
  | "away";

/** Which tools a hook runs around. Other than any, only with the two moments around a tool. */
export type HookTools =
  /** Every tool, or a moment that is around none. */
  | "any"
  /** The ones that run commands. */
  | "shell"
  /** The ones that write files. */
  | "write"
  /** The ones of an MCP server. */
  | "mcp";

/** How a try of a hook ended. */
export interface HookTried {
  /** Declined when the person said no, and then the rest is null or false. */
  readonly answer: Answer;
  /** What it ended with, or null when it did not end by itself. */
  readonly code: number | null;
  /**
   * What it wrote as an error. Empty when Tisty knows a secret in it, and null when it did not run.
   */
  readonly error: Body | null;
  /** The kind of script nothing there runs, as py, and then it did not run. Null otherwise. */
  readonly needs: string | null;
  /** Whether it was stopped for taking too long. */
  readonly timedOut: boolean;
  /** How long it took, or null when it did not run. */
  readonly tookMs: number | null;
}

/** Why a hook found in a file of an assistant cannot be brought. */
export type HookUnfit =
  /** Tisty does not write that moment for this assistant. */
  | "moment"
  /** Tisty does not write that matcher at that moment. */
  | "matcher"
  /** Its matcher covers fewer tools than the one Tisty writes. */
  | "narrower"
  /** It runs a command, not a script file. */
  | "inline"
  /** The path of its script depends on a variable or is relative. */
  | "variable"
  /** It passes the script arguments Tisty would not. */
  | "arguments"
  /** Its kind of script is not one Tisty runs, or its program does not run that kind. */
  | "extension"
  /** Its script is not there. */
  | "missing"
  /** Its script is outside the person's own folder. */
  | "outside"
  /** Its script is too large. */
  | "too-big"
  /** Its script is not text. */
  | "not-text"
  /** Its script holds a password or a key Tisty knows. */
  | "secret"
  /** The name of its file cannot be the name of a hook. */
  | "name-bad"
  /** There is a hook with that name. */
  | "name-taken";

/** What the person should know before bringing a hook. */
export type HookWarning =
  /** Somebody else wrote it. */
  | "third-party"
  /** It answers its assistant by what it prints. */
  | "speaks"
  /** It looks for files beside it. */
  | "beside";

/** One page of a list that can be read to its end. */
export interface ListOfHookListed {
  /** What this page holds. */
  readonly items: readonly HookListed[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}
