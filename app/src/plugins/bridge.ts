import type { Lacks } from "tisty-api";
import type { LeftOff } from "../api/pluginOpened";
import type { HandAt } from "../api/plugins";
import { queued } from "../saving";
import type { Hand, Press } from "./gesture";
import type { Refusal, RefusalData } from "./next/types";
import { type Reason, wordsOf } from "./saying";
import { LIMITS, NUMBERS } from "./served";

// Why a call is let go when its page is, against one that took too long.
export const PAGE_GONE = "page gone";
export const CALL_TIMEOUT_MS = 10_000;
export const TURN_TIMEOUT_MS = 20_000;
// What a plugin does at its own pace and may need Tisty for: silence there counts against it, so it is given the time
// Tisty owed it. Whoever asks for anything else, a ping or a picture, waits what it said it would.
const WORK: ReadonlySet<string> = new Set([
  "capture.keep",
  "command.run",
  "events.changed",
  "mirror.shape",
]);
// The most one call is given that way, so a plugin that always has something asked is still watched.
export const MOST_OWED_MS = 60_000;
// A clock this late is this window's own, held up or asleep: the answer may be in line right behind it.
const BEHIND_MS = 1_000;
export const MOST_PENDING = LIMITS.callsAtOnce;
export const MOST_PER_SECOND = LIMITS.messagesASecond;
const LONGEST_METHOD = 64;
const LARGEST_MESSAGE: number = LIMITS.messageCharacters;
// One a little too long is read to say so by its id; past this, reading it would hold the window.
const READ_AT_MOST = 8 * LARGEST_MESSAGE;
const JSON_RPC = "2.0";

export type { Refusal };

// What a plugin fails at, as Rust's health counts it: never what Tisty refused it.
export type Fault = "silent" | "unreadable" | "flooded" | "navigated";

export interface Theirs {
  readonly message: string;
  readonly data?: unknown;
}

// What Tisty knows of a refusal. The words the plugin gets with it are made as it leaves, and the reason never leaves.
export interface Told {
  readonly data?: object | undefined;
  readonly theirs?: Theirs | undefined;
  readonly reason?: Reason | undefined;
  /** When the plugin failed at what it was asked for a refusal Tisty gave it meanwhile: that one, in Tisty's words. */
  readonly said?: string | undefined;
}

export class BridgeRefusal extends Error {
  readonly code: Refusal;
  readonly data?: object;
  readonly theirs?: Theirs;
  readonly reason?: Reason;
  readonly said?: string;

  constructor(code: Refusal, told: Told = {}) {
    super(code);
    this.code = code;
    if (told.data !== undefined) this.data = told.data;
    if (told.theirs !== undefined) this.theirs = told.theirs;
    if (told.reason !== undefined) this.reason = told.reason;
    if (told.said !== undefined) this.said = told.said;
  }
}

export interface Grant {
  permission: string;
  within?: readonly string[];
}

export type Grants = ReadonlyMap<string, Grant>;

export type Waiting = <T>(asked: Promise<T>) => Promise<T>;

export interface Method {
  permission: string;
  beside?: readonly string[];
  free?: true;
  // Waits on the person, so no clock runs: it ends when they answer or the bridge stops.
  patient?: true;
  // Calls of one line run one at a time, in the order they were sent; the clock of each starts at its turn.
  line?: string | undefined;
  // Written however long it takes: a page told it failed, when it lands later, would write it twice.
  lasting?: true;
  // Held until there is room for it, where any other past the most at once is told busy.
  waits?: true;
  longestAnswer?: number;
  /** How long it may take, when its work is longer than any other call's. */
  within?: number;
  // Aborted when the call runs out of time or the bridge stops, so the work behind it can stop too. What is run
  // through `waiting` holds the clock of whatever Tisty awaits from the plugin: only a question on screen does.
  run(args: unknown, signal?: AbortSignal, waiting?: Waiting, hand?: Typed): Promise<unknown>;
  // Asked for as the call comes in, since a line may hold it past the while a gesture lasts.
  hand?(args: unknown): Typed;
  reach?(args: unknown): string | undefined;
}

/** What the person did behind a write, and where. */
export type Typed = Promise<(Press & HandAt) | undefined>;

export type Methods = Readonly<Record<string, Method>>;

export interface Wiring {
  methods: Methods;
  grants: Grants;
  off?: readonly LeftOff[];
  // Whether the person is at it now, only to tell them what a call of theirs lacks.
  acting?: () => boolean;
  // The person went to give a permission because the page asked for it.
  onPermission?: (permission: string) => void;
  // Whether the person already left the page, which may stay a moment more to say its last words.
  away?: () => boolean;
  hand?: Hand;
  onActed?: (walking?: boolean) => void;
  onMoved?: () => void;
  // Each call of a line as it gets in line, long before its turn.
  onLined?: (work: Promise<unknown>, method: string, args: unknown) => void;
  // What Tisty answered to a call that holds words, before the page hears it.
  onHeld?: (method: string, args: unknown, value: unknown) => Promise<unknown>;
  // That it refused to hold them, before the page hears it.
  onUnheld?: (method: string, args: unknown) => Promise<unknown>;
  // Whether what lasts has no more room, counted beyond this bridge.
  full?: () => boolean;
  onLacking?: (method: string, args: unknown, lacks: Lacks, acting: boolean) => void;
  timeoutMs?: number;
  turnMs?: number;
  mostOwedMs?: number;
  mostPending?: number;
  mostPerSecond?: number;
  // With the fault when the plugin broke the bridge; without one when the window let it go.
  onStopped?: (fault?: Fault) => void;
}

export interface Bridge {
  // `onLate` hears the answer that came once its time had run out. `longest` is the most of the call and of its answer.
  call(
    method: string,
    args?: unknown,
    withinMs?: number,
    onLate?: () => void,
    longest?: number,
  ): Promise<unknown>;
  /** What the page had already asked to write is still written. */
  stop(fault?: Fault): void;
  readonly stopped: boolean;
  // Whether the plugin ever sent a message: only one that talks to Tisty is expected to answer it.
  readonly heard: boolean;
  // When a call of the page was last under way, as `performance.now()` says it: now, while one is.
  readonly usedAt: number;
}

interface RpcError {
  readonly code: number;
  readonly message: Refusal;
  readonly data: RefusalData[keyof RefusalData] & { readonly said: string };
}

interface Reply {
  readonly text: string;
  readonly refused?: RpcError;
  readonly lacks?: Lacks | undefined;
}

const lacksOf = (data: unknown): Lacks | undefined =>
  isRecord(data) && isRecord(data.lacks) ? (data.lacks as unknown as Lacks) : undefined;

const refusal = (message: Refusal, data?: object, reason?: Reason): RpcError => ({
  code: NUMBERS[message],
  message,
  data: { ...data, said: wordsOf(message, lacksOf(data), reason) },
});

const refusedAs = (error: unknown): RpcError =>
  error instanceof BridgeRefusal
    ? refusal(error.code, error.data, error.reason)
    : refusal("failed");

function narrowed(declared?: readonly string[], approved?: readonly string[]) {
  if (!declared) return approved;
  if (!approved) return declared;
  return declared.filter((one) => approved.includes(one));
}

export function granted(declared: readonly Grant[], approved: readonly Grant[]): Grants {
  const kept = new Map<string, Grant>();
  for (const asked of declared) {
    const yes = approved.find((one) => one.permission === asked.permission);
    if (!yes) continue;
    const within = narrowed(asked.within, yes.within);
    kept.set(
      asked.permission,
      within ? { permission: asked.permission, within } : { permission: asked.permission },
    );
  }
  return kept;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function written(message: Record<string, unknown>, longest = LARGEST_MESSAGE): string {
  const text = JSON.stringify({ jsonrpc: JSON_RPC, ...message });
  if (text.length > longest) throw new BridgeRefusal("too-big");
  return text;
}

const refusing = (id: number, error: RpcError): Reply => ({
  text: written({ id, error }),
  refused: error,
  lacks: lacksOf(error.data),
});

function read(text: unknown): { said: unknown; length: number } | undefined {
  if (typeof text !== "string" || text.length > READ_AT_MOST) return undefined;
  try {
    return { said: JSON.parse(text), length: text.length };
  } catch {
    return undefined;
  }
}

function theirsOf(error: unknown): Theirs | undefined {
  if (!isRecord(error) || typeof error.message !== "string") return undefined;
  return error.data === undefined
    ? { message: error.message }
    : { message: error.message, data: error.data };
}

const usable = (id: unknown): id is number =>
  typeof id === "number" && Number.isSafeInteger(id) && id >= 0;

function allowed(method: Method, grant: Grant, args: unknown) {
  if (!grant.within) return true;
  const reached = method.reach?.(args);
  return reached !== undefined && grant.within.includes(reached);
}

export function ungranted(permission: string, off: readonly LeftOff[] = []): Lacks {
  const left = off.find((one) => one.id === permission);
  if (!left) return { by: "person", permission, ask: "never" };
  return { by: "person", permission, ask: left.unasked ? "now" : "settings" };
}

function cutOff<T>(work: Promise<T>, ms: number): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<never>((_, refuse) => {
    timer = setTimeout(() => refuse(new BridgeRefusal("timeout")), ms);
  });
  return Promise.race([work, late]).finally(() => clearTimeout(timer));
}

export function openBridge(port: MessagePort, wiring: Wiring): Bridge {
  const timeoutMs = wiring.timeoutMs ?? CALL_TIMEOUT_MS;
  const turnMs = wiring.turnMs ?? TURN_TIMEOUT_MS;
  const mostOwedMs = wiring.mostOwedMs ?? MOST_OWED_MS;
  const mostPending = wiring.mostPending ?? MOST_PENDING;
  const mostPerSecond = wiring.mostPerSecond ?? MOST_PER_SECOND;
  let second = 0;
  let heardThisSecond = 0;
  const waiting = new Map<
    number,
    {
      done: (value: unknown) => void;
      refuse: (why: BridgeRefusal) => void;
      timer: ReturnType<typeof setTimeout>;
      since: number;
      longest: number;
    }
  >();
  const overdue = new Map<number, () => void>();
  let refusals = 0;
  const gave = new Map<string, { readonly turn: number; readonly said: string }>();
  // While the person answers a question of this plugin, what Tisty awaits from it waits too: the plugin may be
  // waiting for that answer itself, and their reading time is no silence of its own.
  let withPerson = 0;
  const held = new Set<() => void>();
  const unanswered = new Set<number>();
  // How long Tisty has owed the plugin some answer, one or many at once. What waits on the person is counted by `withPerson`.
  let owing = 0;
  let owedMs = 0;
  let owingSince = 0;
  const owed = () => owedMs + (owing > 0 ? performance.now() - owingSince : 0);
  const halting = new Set<AbortController>();
  let running = 0;
  const lined: (() => void)[] = [];
  let asked = 0;
  let stopped = false;
  let heard = false;
  let lastUsed = performance.now();

  const send = (text: string) => {
    if (!stopped) port.postMessage(text);
  };

  const refuse = (id: number | null, error: RpcError) => send(written({ id, error }));

  const outcome = async (
    id: number,
    work: Promise<unknown>,
    halt: AbortController,
    { patient, lasting, longestAnswer, within = timeoutMs }: Method,
    turn?: Promise<void>,
  ): Promise<Reply> => {
    try {
      if (turn && !lasting) await cutOff(Promise.race([turn, work]), turnMs);
      const result = await (patient || lasting ? work : cutOff(work, within));
      return { text: written({ id, result: result ?? null }, longestAnswer) };
    } catch (error) {
      if (error instanceof BridgeRefusal && error.code === "timeout") halt.abort();
      return refusing(id, refusedAs(error));
    }
  };

  const onPerson: Waiting = async (asked) => {
    withPerson += 1;
    try {
      return await asked;
    } finally {
      withPerson -= 1;
      if (withPerson === 0) {
        const again = [...held];
        held.clear();
        for (const one of again) one();
      }
    }
  };

  const answer = async (asked: Record<string, unknown>) => {
    const { id, method: name, params = {} } = asked;
    if (!usable(id) || typeof name !== "string")
      return refuse(usable(id) ? id : null, refusal("malformed"));
    if (unanswered.has(id)) return;
    const atIt = () => wiring.acting?.() ?? false;
    const acting = atIt();
    unanswered.add(id);
    const reply = ({ text, refused, lacks }: Reply) => {
      unanswered.delete(id);
      lastUsed = performance.now();
      if (refused) {
        refusals += 1;
        gave.set(refused.message, { turn: refusals, said: refused.data.said });
      }
      send(text);
      if (lacks) wiring.onLacking?.(name, params, lacks, acting || atIt());
    };
    const no = (why: Refusal, data?: object) => reply(refusing(id, refusal(why, data)));
    const method =
      name.length <= LONGEST_METHOD && Object.prototype.hasOwnProperty.call(wiring.methods, name)
        ? wiring.methods[name]
        : undefined;
    // What lasts has a room of its own, so no reading of the page takes the place of what it writes.
    const crowded = running >= mostPending;
    if (crowded && !method?.waits && !(method?.lasting && wiring.full)) return no("busy");
    if (!method) return no("unknown");
    if (!isRecord(params)) return no("invalid");
    if (!method.free) {
      const { permission, beside = [] } = method;
      const ways = [permission, ...beside];
      const grant = ways.map((one) => wiring.grants.get(one)).find((one) => one !== undefined);
      if (!grant) {
        const lacking = ways.find((one) => wiring.off?.some((left) => left.id === one));
        return no("denied", { lacks: ungranted(lacking ?? permission, wiring.off) });
      }
      if (!allowed(method, grant, params)) return no("missing");
    }
    if (method.lasting && wiring.full?.()) return no("busy");
    // One of a line has its turn there: held for room too, it would stop what is behind it, which may be what fills it.
    const held = crowded && method.waits && !method.line;
    const room = held ? new Promise<void>((free) => lined.push(free)) : undefined;
    if (!room) running += 1;
    const owes = !method.patient;
    if (owes && owing === 0) owingSince = performance.now();
    if (owes) owing += 1;
    const halt = new AbortController();
    halting.add(halt);
    const hand = method.hand?.(params);
    let begun = () => {};
    const turn = method.line
      ? new Promise<void>((begin) => {
          begun = begin;
        })
      : undefined;
    const run = async () => {
      await room;
      // Given up while it waited, it was already told so, and is never sent; what the page left behind still is.
      if (halt.signal.aborted && (method.waits || halt.signal.reason !== PAGE_GONE))
        throw new BridgeRefusal("stopped");
      begun();
      return method.run(params, halt.signal, onPerson, hand);
    };
    const work = method.line ? queued(method.line, run) : Promise.resolve().then(run);
    if (method.line) wiring.onLined?.(work, name, params);
    // A command or a capture waits for what it writes: told it failed meanwhile, the person would ask for it again.
    if (method.lasting) void onPerson(work).catch(() => undefined);
    const release = () => {
      running -= 1;
      const next = running < mostPending ? lined.shift() : undefined;
      if (next) {
        running += 1;
        next();
      }
      lastUsed = performance.now();
      halting.delete(halt);
    };
    work.then(release, release);
    const answers = await outcome(id, work, halt, method, turn);
    if (owes) owing -= 1;
    if (owes && owing === 0) owedMs += performance.now() - owingSince;
    reply(answers);
  };

  const oversized = ({ id, method }: Record<string, unknown>) => {
    if (method !== undefined) return refuse(usable(id) ? id : null, refusal("too-big"));
    const pending = usable(id) ? waiting.get(id) : undefined;
    if (!pending || !usable(id)) return;
    waiting.delete(id);
    clearTimeout(pending.timer);
    pending.refuse(new BridgeRefusal("too-big"));
  };

  const most = ({ id, method }: Record<string, unknown>): number => {
    const pending = method === undefined && usable(id) ? waiting.get(id) : undefined;
    return pending?.longest ?? LARGEST_MESSAGE;
  };

  const settle = ({ id, ...said }: Record<string, unknown>): boolean => {
    if (!usable(id)) return false;
    overdue.get(id)?.();
    overdue.delete(id);
    const pending = waiting.get(id);
    if (!pending) return false;
    waiting.delete(id);
    clearTimeout(pending.timer);
    if ("error" in said) {
      const theirs = theirsOf(said.error);
      const same = theirs && gave.get(theirs.message);
      const ours = same && same.turn > pending.since ? same.said : undefined;
      pending.refuse(new BridgeRefusal("failed", { theirs, said: ours }));
    } else if ("result" in said) pending.done(said.result);
    else pending.refuse(new BridgeRefusal("invalid"));
    return true;
  };

  const flooding = () => {
    const now = Math.floor(Date.now() / 1000);
    if (now !== second) {
      second = now;
      heardThisSecond = 0;
    }
    heardThisSecond += 1;
    return heardThisSecond > mostPerSecond;
  };

  port.onmessage = (event: MessageEvent) => {
    if (stopped) return;
    if (flooding()) return end("flooded");
    heard = true;
    const got = read(event.data);
    if (!got) {
      refuse(null, refusal("unreadable"));
      return end("unreadable");
    }
    const { said } = got;
    if (!isRecord(said) || said.jsonrpc !== JSON_RPC) return refuse(null, refusal("malformed"));
    if (got.length > most(said)) return oversized(said);
    if ("method" in said) return void answer(said);
    if (!settle(said) && !("result" in said) && !("error" in said))
      refuse(usable(said.id) ? said.id : null, refusal("malformed"));
  };

  const bridge: Bridge = {
    get stopped() {
      return stopped;
    },
    get heard() {
      return heard;
    },
    get usedAt() {
      return unanswered.size > 0 || running > 0 ? performance.now() : lastUsed;
    },
    call(method, args, withinMs = timeoutMs, onLate, longest = LARGEST_MESSAGE) {
      if (stopped) return Promise.reject(new BridgeRefusal("stopped"));
      if (waiting.size >= mostPending) return Promise.reject(new BridgeRefusal("busy"));
      asked += 1;
      const id = asked;
      let text: string;
      try {
        text = written({ id, method, params: args ?? {} }, longest);
      } catch (error) {
        return Promise.reject(error);
      }
      return new Promise((done, refuse) => {
        let lends = WORK.has(method) ? mostOwedMs : 0;
        let excused = false;
        let owedBefore = 0;
        let due = { ran: 0, clock: 0 };
        const late = () => {
          if (withPerson > 0) return void held.add(() => again(withinMs));
          const behind = Math.max(performance.now() - due.ran, Date.now() - due.clock);
          if (!excused && behind > BEHIND_MS) {
            excused = true;
            return again(withinMs);
          }
          const lent = Math.min(owed() - owedBefore, lends);
          if (lent >= 1) {
            lends -= lent;
            return again(lent);
          }
          waiting.delete(id);
          if (onLate) overdue.set(id, onLate);
          refuse(new BridgeRefusal("timeout"));
        };
        const timed = (ms: number) => {
          owedBefore = owed();
          due = { ran: performance.now() + ms, clock: Date.now() + ms };
          return setTimeout(late, ms);
        };
        const again = (ms: number) => {
          const pending = waiting.get(id);
          if (pending) pending.timer = timed(ms);
        };
        waiting.set(id, { done, refuse, timer: timed(withinMs), since: refusals, longest });
        send(text);
      });
    },
    stop(fault) {
      end(fault, PAGE_GONE);
    },
  };

  function end(fault?: Fault, left?: typeof PAGE_GONE) {
    if (stopped) return;
    stopped = true;
    for (const pending of waiting.values()) {
      clearTimeout(pending.timer);
      pending.refuse(new BridgeRefusal("stopped"));
    }
    waiting.clear();
    overdue.clear();
    held.clear();
    for (const halt of halting) halt.abort(left);
    halting.clear();
    port.onmessage = null;
    port.close();
    wiring.onStopped?.(fault);
  }
  return bridge;
}
