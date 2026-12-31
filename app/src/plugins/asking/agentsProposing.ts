import type { Answer } from "tisty-api";
import type { OpenPlugin } from "../../api/pluginOpened";
import {
  type AgentsWritten,
  pluginAgentsEntry,
  pluginAgentsHook,
  pluginAgentsWrite,
} from "../../api/plugins";
import { called } from "../kept/called";
import { type Hand, handless } from "../kept/gesture";
import type { Methods, Waiting } from "../kept/method";
import { saidEnough, saidNo, saidNoTo, saidYes } from "../kept/noes";
import {
  type AgentsAsked,
  askPerson,
  type EntryAsked,
  type HookAsked,
  LEAVES_OUT,
  LeftOut,
  oneAtATime,
} from "./asking";
import { leaveShort } from "./leftShort";

export const AGENTS_WRITES = [
  "agents.setHere",
  "agents.addLead",
  "agents.createRule",
  "agents.copyRule",
  "agents.createSkill",
  "agents.moveSkill",
  "agents.resolveShort",
  "agents.setHeader",
] as const;

export const AGENTS_HOOKS = ["agents.createHook", "agents.setHook"] as const;
export const AGENTS_ENTRIES = ["agents.setHookEntry"] as const;

type Method =
  (typeof AGENTS_WRITES)[number] | (typeof AGENTS_HOOKS)[number] | (typeof AGENTS_ENTRIES)[number];
type Yes = (id: string, ticket: string, marked: readonly string[]) => Promise<AgentsWritten>;
type Shown<T> = T extends { readonly plugin: string } ? Omit<T, "plugin"> : never;

const MAKES: readonly Method[] = [
  "agents.createRule",
  "agents.copyRule",
  "agents.createSkill",
  "agents.createHook",
];

type Looked =
  | { readonly kind: "settled" }
  | ({ readonly ticket: string; readonly print: string } & Shown<
      AgentsAsked | HookAsked | EntryAsked
    >);

interface Ended {
  readonly answer: Answer;
  readonly id?: string | null;
}

// Rust hands what would change to the window alone: the plugin learns how it ended and the id of what was made.
async function changed(
  plugin: OpenPlugin,
  hand: Hand,
  method: Method,
  yes: Yes,
  args: unknown,
  signal: AbortSignal | undefined,
  waiting: Waiting,
): Promise<Ended> {
  const ended = (answer: Ended["answer"], id: string | null = null): Ended =>
    MAKES.includes(method) ? { answer, id } : { answer };
  const claim = await hand.claimToAsk();
  if (!claim) throw handless();
  if (saidEnough(plugin)) return ended("declined");
  const looked = (await called(plugin.id, method, args, signal)) as Looked;
  if (looked.kind === "settled") return ended("done");
  let failed = false;
  const failing = (problem: unknown): never => {
    failed = true;
    throw problem;
  };
  const { ticket, print, ...shown } = looked;
  if (saidNoTo(plugin, print)) return ended("declined");
  // A command may have ended while Rust looked, or the gesture gone to another call.
  if (!claim()) throw handless();
  let done: { id: string | null } | undefined;
  const write = async (marked: readonly string[]) => {
    const written = await yes(plugin.id, ticket, marked).catch(failing);
    done = { id: written.id };
    if (written.left.length > 0) throw new LeftOut(written.left);
  };
  await waiting(askPerson({ ...shown, plugin: plugin.name, from: plugin }, write, signal));
  if (done) {
    saidYes(plugin);
    hand.agreed();
    return ended("done", done.id);
  }
  if (!signal?.aborted) {
    saidNo(plugin, print, failed);
    hand.refused();
  }
  return ended(failed ? "failed" : "declined");
}

function proposed(
  plugin: OpenPlugin,
  hand: Hand,
  names: readonly Method[],
  permission: string,
  yes: Yes,
): Methods {
  const methods: Record<string, Methods[string]> = {};
  for (const method of names)
    methods[method] = {
      permission,
      patient: true,
      run: (args, signal, waiting = (asked) => asked) =>
        oneAtATime(plugin.id, () => changed(plugin, hand, method, yes, args, signal, waiting)),
    };
  return methods;
}

const SHORT = "agents.resolveShort";

async function left(
  plugin: OpenPlugin,
  hand: Hand,
  args: { readonly ids: readonly string[] },
  signal?: AbortSignal,
): Promise<Ended> {
  const claim = await hand.claim();
  if (!claim) throw handless();
  await called(plugin.id, SHORT, args, signal);
  if (!claim()) throw handless();
  leaveShort(args.ids);
  return { answer: "done" };
}

export const writesAgents = (plugin: OpenPlugin, hand: Hand): Methods => {
  const all = proposed(plugin, hand, AGENTS_WRITES, "agents.write", (id, ticket) =>
    pluginAgentsWrite(id, ticket),
  );
  const { run, ...short } = all[SHORT];
  const settles: typeof run = (args, ...rest) => {
    const asked = args as { ids: readonly string[]; answer?: unknown } | undefined;
    return asked?.answer === "leave" ? left(plugin, hand, asked, rest[0]) : run(args, ...rest);
  };
  return { ...all, [SHORT]: { ...short, run: settles } };
};

export const writesHooks = (plugin: OpenPlugin, hand: Hand): Methods => ({
  ...proposed(plugin, hand, AGENTS_HOOKS, "agents.hooks", (id, ticket, marked) =>
    pluginAgentsHook(id, ticket, !marked.includes(LEAVES_OUT)),
  ),
  ...proposed(plugin, hand, AGENTS_ENTRIES, "agents.hooks", (id, ticket) =>
    pluginAgentsEntry(id, ticket),
  ),
});
