import { useSyncExternalStore } from "react";
import type {
  AgentLeaning,
  AgentsCreateHookArgs,
  HookEvent,
  HookPlace,
  HookTools,
  Lacks,
} from "tisty-api";
import type { WaitingShown } from "../../api/clashes";
import type { AgentChange, Drafted, DraftWhom, Line } from "../../api/linkedFiles";
import type { AccountSite } from "../../api/pluginAccounts";
import type { SiteLooked } from "../../api/pluginGivenSites";
import type { MirrorsShown, MirrorUndone } from "../../api/pluginMirrors";
import type { OpenPlugin } from "../../api/pluginOpened";
import type { PlaceOffer, PlacesShown } from "../../api/pluginPlaces";
import type { ScriptShown } from "../../api/pluginScripts";
import type { RunWorks, WhichPermission } from "../../api/plugins";
import type { CallShown, ReviewShown } from "../../api/reviews";
import { BridgeRefusal } from "../kept/refusal";
import type { ReviewLeaning } from "../kept/types";

// One file or folder outside Tisty a plugin asks for: the name its manifest gives it, and where that is on this computer.
export interface Target {
  readonly pattern: string;
  readonly at: string;
  // Other patterns of the same question whose yes reaches this one too.
  readonly inside: readonly string[];
}

export const reached = (one: Target, marked: { includes(pattern: string): boolean }) =>
  marked.includes(one.pattern) || one.inside.some((wider) => marked.includes(wider));

export type NewHook = Omit<AgentsCreateHookArgs, "kind" | "key"> & { readonly kind: "new" };

export interface TargetsAsked {
  readonly kind: "targets";
  readonly plugin: string;
  readonly granted: readonly string[];
  readonly targets: readonly Target[];
}

/** Folders or files of the person's that a plugin wants to use; `pick` opens the system's own way to look for one. */
export interface PlacesAsked {
  readonly kind: "places";
  readonly plugin: string;
  readonly shown: PlacesShown;
  pick(): Promise<readonly PlaceOffer[]>;
}

/** What a plugin wants Tisty to keep in step from now on: which documents, with which files and in which ways. */
export interface MirrorsAsked {
  readonly kind: "mirrors";
  readonly plugin: string;
  readonly shown: MirrorsShown;
}

/** What a plugin wants Tisty to keep in step no more, and the files it would take away with it. */
export interface MirrorUndoneAsked {
  readonly kind: "undone";
  readonly plugin: string;
  readonly shown: MirrorUndone;
}

/** An address a plugin wants to connect to; `look` tells where the one the person wrote leads. */
export interface SiteAsked {
  readonly kind: "site";
  readonly plugin: string;
  /** What the plugin proposes, or nothing. */
  readonly address: string;
  readonly why: string;
  /** Tisty asks for each thing this plugin sends. */
  readonly asks: boolean;
  look(said: string): Promise<SiteLooked>;
}

/** An account a plugin wants the person to sign in to, in their own browser. */
export interface AccountAsked {
  readonly kind: "account";
  readonly plugin: string;
  readonly service: string;
  readonly sites: readonly AccountSite[];
  readonly scopes: readonly string[];
  /** Tisty asks for each thing this plugin sends. */
  readonly asks: boolean;
  /** Gives it up while the browser is open. */
  leave(): Promise<void>;
}

// A file as it stands and as it would be left, for the person to see before it changes.
export interface WriteAsked {
  readonly kind: "write";
  readonly plugin: string;
  readonly does:
    | "makes"
    | "changes"
    | "removes"
    | "takes"
    | "restores"
    | "adopts"
    | "keeps"
    | "theirs"
    | "strikes"
    | "returns"
    // A piece the person wrote goes out of its file, back where it was, or where a new one would go.
    | "asides"
    | "gives"
    | "givesElsewhere"
    // What was taken out of its file is kept no more, and no file changes.
    | "forgets";
  // Empty for what a document of Tisty would lose.
  readonly at: string;
  readonly title: string | null;
  readonly lines: readonly Line[];
  readonly onlyEndings: boolean;
  // The lines end another way too, beside what changes in them.
  readonly endings: boolean;
  // Longer than the lines shown of it.
  readonly cut?: boolean;
  // All that comes in, when it is too long to compare and the person has to read it.
  readonly whole?: string;
  // A line that carries a secret is shown with a veil over it.
  readonly veiled?: boolean;
  // An assistant reads that document, and the yes lets it read these words too.
  readonly forAssistants?: boolean;
}

// A script to run once on this computer, whole.
export interface ProcessAsked extends RunWorks {
  readonly kind: "process";
  readonly plugin: string;
  readonly name: string;
  // The program that runs it here.
  readonly with: string;
  readonly script: string;
  readonly lines: number;
  readonly seconds: number;
  // Set for a hook the person tries: it is a script of theirs, run here or in a WSL distribution.
  readonly hook?: { readonly distro: string | null };
  // What it reads from its standard input.
  readonly input?: string | null;
  readonly secretInInput?: boolean;
}

/** Scripts that other programs may run from then on, whenever they want. */
export interface ScriptsAsked {
  readonly kind: "scripts";
  readonly plugin: string;
  readonly scripts: readonly ScriptShown[];
}

export interface TogetherAsked {
  readonly kind: "together";
  readonly plugin: string;
  readonly files: readonly ({
    readonly ticket: string;
    readonly does: Exclude<
      WriteAsked["does"],
      "keeps" | "theirs" | "strikes" | "returns" | "asides" | "gives" | "givesElsewhere" | "forgets"
    >;
  } & Omit<WriteAsked, "kind" | "plugin" | "does">)[];
}

// A change to the rules and skills of agents: every file it writes, and whose words leave one.
// Why a file of the change stays as it is: other words are there, the person took it away, its agent is paused, it has
// no words, it is a link or cannot be read, or somebody changed it.
export type LeftFor = "asks" | "gone" | "paused" | "empty" | "shut" | "changed";

export interface Untouched {
  readonly at: string;
  readonly why: LeftFor;
}

export interface Goes {
  readonly title: string;
  readonly to: string | null;
}

export interface AgentsAsked {
  readonly kind: "agents";
  readonly plugin: string;
  readonly does:
    | "applies"
    | "leaves"
    | "quits"
    | "leads"
    | "makes"
    | "copies"
    | "starts"
    | "moves"
    | "replaces"
    | "heads"
    | "retimes"
    | "gives"
    | "words"
    | "goesHere"
    | "goesAll"
    | "goesOut"
    | "sorts"
    | "founds"
    | "foundsHook"
    | "adds";
  readonly title: string | null;
  // Every skill it gives at once; none for any other change, which names its own in title.
  readonly titles: readonly string[];
  // The assistant a rule or a skill is for; null for all of them.
  readonly to: string | null;
  readonly loses: readonly string[];
  // Folders whose copies Tisty stops keeping, and leaves there.
  readonly loose: readonly string[];
  readonly untouched: readonly Untouched[];
  // Whether the other computers take the change too.
  readonly everywhere: boolean;
  readonly rule: Omit<WriteAsked, "kind" | "plugin"> | null;
  // The headers of each document a call would change, as they are and as they would be, or all that each of several
  // new ones says, with what is odd of it.
  readonly docs?: readonly (Pick<AgentsAsked, "odd"> & Omit<WriteAsked, "kind" | "plugin">)[];
  // Those that change folder as well, and the folder each goes to; null for none.
  readonly goes?: readonly Goes[];
  // Whether none of those documents applies on this computer.
  readonly elsewhere?: boolean;
  // Whether Tisty writes no file of an agent after it.
  readonly savesOnly?: boolean;
  // What a new document says that Tisty would not write by itself, which an agent already has as it is.
  readonly odd?: readonly ("memory" | "name" | "about")[];
  readonly files: readonly ({ readonly assistant: string } & Omit<WriteAsked, "kind" | "plugin">)[];
  // It talks or talked with an agent, so what it asks may come from one.
  readonly talks?: boolean;
}

// Why an agent the hook names does not take it.
export type HookIdle = Exclude<HookPlace["state"], "there" | "missing" | "astray">;

/** Marked at the yes to taking a hook out: the agents stay without the entry of their own that Tisty had taken. */
export const LEAVES_OUT = "leaves-out";

// A script the agents of this computer would run: shown whole, with every file that would name it or stop naming it.
export interface HookAsked {
  readonly kind: "hook";
  readonly plugin: string;
  readonly does: "makes" | "brings" | "registers" | "unregisters";
  readonly name: string;
  readonly script: string | null;
  readonly event: HookEvent;
  readonly tools: HookTools;
  readonly seconds: number;
  readonly agents: readonly string[];
  // Where the script it brings is.
  readonly source: string | null;
  readonly distro: string | null;
  readonly came: { readonly via: string | null; readonly at: string } | null;
  // The kind of script nothing here runs.
  readonly needs: string | null;
  readonly warns: readonly ("third-party" | "speaks" | "beside")[];
  readonly everywhere: boolean;
  // Whether agents may work in Tisty: with it shut, the hook lets every call through.
  readonly door: boolean;
  /** The person has it paused, and their yes resumes it. */
  readonly paused: boolean;
  readonly files: readonly {
    readonly agent: string;
    readonly at: string;
    readonly does: "writes" | "leaves" | "returns" | "stays";
    readonly raw: string | null;
  }[];
  readonly idle: readonly { readonly agent: string; readonly why: HookIdle }[];
}

/** What waits in a document of the agents: approved, discarded where it can be, or left for later. */
export interface ChangeAsked {
  readonly kind: "change";
  readonly plugin: string;
  readonly change: AgentChange;
  /** The button the person pressed in the page of the plugin: it only stands out here. */
  readonly leaning: AgentLeaning | null;
}

// An agent's own entry of a hook Tisty runs now: taken out of its file, put back, or left out for good.
export interface EntryAsked {
  readonly kind: "entry";
  readonly plugin: string;
  readonly does: "takes" | "returns" | "forgets";
  // The agent, as the person knows it.
  readonly name: string;
  readonly at: string;
  readonly raw: string;
  readonly script: string;
  readonly codex: boolean;
}

/** What an assistant proposed to make: the person approves it for somebody, discards it, or leaves it for later. */
export interface DraftAsked {
  readonly kind: "draft";
  readonly plugin: string;
  readonly draft: Drafted;
  /** The button the person pressed in the page of the plugin: it only stands out here. */
  readonly leaning: AgentLeaning | null;
  settle(whom: DraftWhom | null): Promise<void>;
}

/** A call that waited, opened by the person. */
export interface CallAsked {
  readonly kind: "call";
  readonly plugin: string;
  readonly call: CallShown;
}

/** What a mirror keeps waiting: which of two stays, or a yes. */
export interface ClashAsked {
  readonly kind: "clash";
  readonly plugin: string;
  readonly clash: WaitingShown;
  readonly leaning: ReviewLeaning | null;
}

/** What a plugin proposed, for the person to take or leave. */
export interface ReviewAsked {
  readonly kind: "review";
  readonly plugin: string;
  readonly review: ReviewShown;
  /** What stands out to begin with, as whoever opened it suggests. */
  readonly leaning: ReviewLeaning | null;
}

// Tisty's own dialog to bring what the agents have; `brought` hears how many came in: none when it could not be done.
export interface ImportAsked {
  readonly kind: "import";
  readonly plugin: string;
  /** The files of the agents are looked for anew, and only what is new comes ticked. */
  readonly again: boolean;
  brought(many: number): void;
  /** It looked again and there is nothing to bring. */
  nothing(): void;
}

// Tisty's own first dialog of Agents, or what waits for the person there; `brought` hears how many came in, as above.
export interface SyncAsked {
  readonly kind: "sync";
  readonly plugin: string;
  brought(many: number): void;
}

export class LeftOut extends Error {
  constructor(readonly tickets: readonly string[]) {
    super("some files were not written");
  }
}

export interface PermissionAsked {
  readonly kind: "permission";
  readonly plugin: string;
  readonly lacks: Lacks;
  /** Which one, when the plugin asks for the same more than once. */
  readonly which?: WhichPermission;
  readonly folders: readonly string[];
}

// Which plugin asks and who answers for it: its name alone could be any other's.
export interface AskedBy {
  readonly from: Pick<OpenPlugin, "id" | "provenance">;
}

export type Asked = AskedBy &
  (
    | TargetsAsked
    | PlacesAsked
    | MirrorsAsked
    | MirrorUndoneAsked
    | SiteAsked
    | AccountAsked
    | WriteAsked
    | ProcessAsked
    | ScriptsAsked
    | TogetherAsked
    | PermissionAsked
    | AgentsAsked
    | HookAsked
    | EntryAsked
    | DraftAsked
    | ChangeAsked
    | ReviewAsked
    | CallAsked
    | ClashAsked
    | ImportAsked
    | SyncAsked
  );

// What the person left marked; null when they said no or the plugin went away first.
export type Answer = readonly string[] | null;

export interface Question {
  readonly asked: Asked;
  no(): void;
  // Does what the person said yes to. When it fails the question stays, so they see it did not happen.
  yes(marked: readonly string[]): Promise<void>;
}

let question: Question | null = null;
const listeners = new Set<() => void>();

function put(next: Question | null) {
  question = next;
  for (const one of listeners) one();
}

export const isAsked = (asked: Asked) => question?.asked === asked;
export const asksNow = () => question !== null;

const covered = () => document.querySelector('[aria-modal="true"]') !== null;

// Only the person answers, and to one question at a time: a second one, or one that would come up under or over
// another dialog, is refused and never queued.
export function askPerson(
  asked: Asked,
  act: (marked: readonly string[]) => Promise<void>,
  signal?: AbortSignal,
): Promise<Answer> {
  if (question || covered()) return Promise.reject(new BridgeRefusal("busy"));
  if (signal?.aborted) return Promise.resolve(null);
  return new Promise((done) => {
    let acting = false;
    const shut = () => {
      if (question !== mine) return false;
      signal?.removeEventListener("abort", gone);
      put(null);
      return true;
    };
    const gone = () => {
      if (!acting && shut()) done(null);
    };
    const mine: Question = {
      asked,
      no() {
        if (!acting && shut()) done(null);
      },
      async yes(marked) {
        if (acting || question !== mine) return;
        acting = true;
        try {
          await act(marked);
        } catch (problem) {
          acting = false;
          if (signal?.aborted) gone();
          throw problem;
        }
        if (shut()) done(marked);
      },
    };
    signal?.addEventListener("abort", gone, { once: true });
    put(mine);
  });
}

// One question of a plugin at a time, whichever of its frames asks, until what the person said is done.
const busy = new Set<string>();

export async function oneAtATime<T>(plugin: string, run: () => Promise<T>): Promise<T> {
  if (busy.has(plugin)) throw new BridgeRefusal("busy");
  busy.add(plugin);
  try {
    return await run();
  } finally {
    busy.delete(plugin);
  }
}

const now = () => question;

export function useQuestion(): Question | null {
  return useSyncExternalStore(
    (changed) => {
      listeners.add(changed);
      return () => listeners.delete(changed);
    },
    now,
    now,
  );
}
