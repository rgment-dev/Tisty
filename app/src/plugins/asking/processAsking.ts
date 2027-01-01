import type { HookTried, ProcessEnded } from "tisty-api";
import type { OpenPlugin } from "../../api/pluginOpened";
import {
  callToken,
  type HookRan,
  type ProcessRan,
  pluginAgentsTry,
  pluginCancel,
  pluginProcessYes,
} from "../../api/plugins";
import { PLUGIN_API_NEXT } from "../../featureFlags";
import { called } from "../kept/called";
import { type Hand, handless } from "../kept/gesture";
import type { Methods, Waiting } from "../kept/method";
import { saidEnough, saidNo, saidNoTo, saidYes } from "../kept/noes";
import { BridgeRefusal, refused } from "../kept/refusal";
import { askPerson, oneAtATime, type ProcessAsked } from "./asking";

export const RUN_METHOD = "processes.run";
export const TRY_METHOD = "agents.runHook";

/** A plugin of 1.0 is told neither what the script wrote nor how much of it was covered. */
type Ended = Omit<ProcessEnded, "output" | "veiled"> &
  Partial<Pick<ProcessEnded, "output" | "veiled">>;

const DECLINED = {
  answer: "declined",
  code: null,
  error: null,
  timedOut: false,
  tookMs: null,
} as const;

const DECLINED_NEXT = { ...DECLINED, output: null, veiled: 0 } as const;

// All it may write, to both, with each character of it escaped.
const LONGEST_RUN = PLUGIN_API_NEXT ? 7_000_000 : undefined;

type Shown = Omit<ProcessAsked, "kind" | "plugin" | "hook">;
type Looked<T> = {
  readonly ticket: string;
  readonly print: string;
  /** Of a plugin that talked with an agent: the window of what leaves asks, once told to start. */
  readonly askedApart?: true;
} & T;

// How a method shows what runs, starts it at the yes and tells its end.
interface Kind<T extends Shown, R extends ProcessRan, E> {
  readonly method: string;
  declined(plugin: OpenPlugin): E;
  asked(shown: T): Shown & Pick<ProcessAsked, "hook">;
  yes(plugin: string, ticket: string, call: string, apart: boolean): Promise<R>;
  ended(ran: R): E;
}

const SCRIPT: Kind<Shown, ProcessRan, Ended> = {
  method: RUN_METHOD,
  declined: ({ speaksNext }) => (speaksNext ? DECLINED_NEXT : DECLINED),
  asked: (shown) => shown,
  yes: (...said) => pluginProcessYes(...said),
  ended: (ran) => ({ answer: "done", ...ran }),
};

const HOOK: Kind<Shown & { readonly distro: string | null }, HookRan, HookTried> = {
  method: TRY_METHOD,
  declined: () => ({ ...DECLINED, needs: null }),
  asked: ({ distro, ...shown }) => ({ ...shown, hook: { distro } }),
  yes: (...said) => pluginAgentsTry(...said),
  ended: (ran) => ({ answer: "done", ...ran }),
};

// The run belongs to the call: once the plugin goes away, whatever still runs is stopped.
function ran<R>(
  plugin: string,
  start: (call: string) => Promise<R>,
  signal?: AbortSignal,
): Promise<R> {
  const call = callToken();
  const stop = () => void pluginCancel(plugin, call).catch(() => undefined);
  const running = start(call);
  if (signal?.aborted) stop();
  signal?.addEventListener("abort", stop, { once: true });
  return running.catch(refused).finally(() => signal?.removeEventListener("abort", stop));
}

async function askedToRun<T extends Shown, R extends ProcessRan, E>(
  kind: Kind<T, R, E>,
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<E> {
  const claim = await hand.claimToAsk();
  if (!claim) throw handless();
  if (saidEnough(plugin)) return kind.declined(plugin);
  const looked = (await called(plugin.id, kind.method, args, signal)) as Looked<T>;
  const { ticket, print, askedApart, ...shown } = looked;
  if (saidNoTo(plugin, print)) return kind.declined(plugin);
  // A command may have ended while Rust looked, or the gesture gone to another call.
  if (!claim()) throw handless();
  const question = {
    ...kind.asked(shown as unknown as T),
    kind: "process",
    plugin: plugin.name,
    from: plugin,
  } as const;
  const yes = askedApart || (await waiting(askPerson(question, async () => undefined, signal)));
  if (!yes) {
    if (!signal?.aborted) {
      saidNo(plugin, print);
      hand.refused();
    }
    return kind.declined(plugin);
  }
  if (!askedApart) saidYes(plugin);
  const start = (call: string) => kind.yes(plugin.id, ticket, call, askedApart === true);
  let ended: R;
  try {
    ended = await waiting(ran(plugin.id, start, signal));
  } catch (error) {
    if (!(error instanceof BridgeRefusal && error.code === "declined")) throw error;
    hand.refused();
    return kind.declined(plugin);
  }
  // The plugin hears of the yes only now, so its room for one more question starts here, and one cut short leaves none.
  if (ended.code !== null) hand.agreed();
  return kind.ended(ended);
}

// Asked for on every run and never remembered: the person reads the whole script each time it is to run.
export const runs = (plugin: OpenPlugin, hand: Hand): Methods => ({
  [RUN_METHOD]: {
    permission: "processes.run",
    patient: true,
    longestAnswer: LONGEST_RUN,
    run: (args, signal, waiting) =>
      oneAtATime(plugin.id, () => askedToRun(SCRIPT, plugin, hand, args, signal, waiting)),
  },
  [TRY_METHOD]: {
    permission: "agents.hooks",
    patient: true,
    run: (args, signal, waiting) =>
      oneAtATime(plugin.id, () => askedToRun(HOOK, plugin, hand, args, signal, waiting)),
  },
});
