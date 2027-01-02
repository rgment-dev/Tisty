import { onToldHere } from "../../../api/events";
import {
  callToken,
  pluginCancel,
  pluginUnwatch,
  pluginWatch,
  pluginWatched,
  pluginWatchJudged,
} from "../../../api/plugins";
import { argued } from "../../kept/argued";
import type { Bridge, Wiring } from "../../kept/bridge";
import type { Family } from "../../kept/family";
import { onGroups } from "../../kept/linksSeen";
import { onLook } from "../../kept/look";
import type { Finishes, Methods } from "../../kept/method";
import { BridgeRefusal, refusalOf } from "../../kept/refusal";
import type { Refusal } from "../../kept/types";

export const WATCH_METHOD = "live.watch";
export const DROP_METHOD = "live.drop";
export const CHANGED_METHOD = "live.changed";
export const MOST_WATCHED = 16;
// What a month drawn or a whole network may take, as each has when it is asked for by itself.
const READ_WITHIN_MS = 30_000;
const HEARD_WITHIN_MS = 10_000;
const LONGEST_TOLD = 33_000_000;
const APART_MS = 200;
// Reading again never takes more than a fifth of the time, however much there is or however often it moves.
const REST = 4;
const MOST_APART_MS = 30_000;
const AGAIN_MS = 1_000;
const MOST_REFUSED = 3;

// None of these says that it can no longer be read: only that it could not be just now.
const PASSING: ReadonlySet<Refusal> = new Set(["busy", "timeout", "failed", "behind", "changed"]);

type Asked = Pick<Bridge, "call" | "stopped">;

// The words the core says of its own, and what each of them moves.
const MOVES = {
  brought: "sync",
  agentsDoor: "sync",
  agentsTurned: "sync",
} as const;

// What the plugin may read, which moves all it watches.
const REACH = "reach";

type Listener = (area: string, plugin: string | null) => void;
const listeners = new Set<Listener>();
let hearing: Promise<(() => void)[]> | null = null;

const say: Listener = (area, plugin) => {
  for (const one of [...listeners]) one(area, plugin);
};

// The core is heard while some page of this window watches, and by no one else.
async function hears(listener: Listener): Promise<() => void> {
  listeners.add(listener);
  hearing ??= Promise.all([
    onToldHere("pluginMoved", ({ payload }) => say(payload.area, payload.plugin)),
    onToldHere("pluginSettings", ({ payload }) => say("settings", payload)),
    ...(Object.keys(MOVES) as (keyof typeof MOVES)[]).map((word) =>
      onToldHere(word, () => say(MOVES[word], null)),
    ),
  ]);
  const mine = hearing;
  const leaves = () => {
    listeners.delete(listener);
    if (listeners.size > 0 || hearing !== mine) return;
    hearing = null;
    void mine.then((all) => {
      for (const one of all) one();
    });
  };
  try {
    await mine;
  } catch (error) {
    if (hearing === mine) hearing = null;
    leaves();
    throw error;
  }
  return leaves;
}

const digest = async (value: unknown): Promise<string> => {
  const said = new TextEncoder().encode(JSON.stringify(value));
  return String.fromCharCode(...new Uint8Array(await crypto.subtle.digest("SHA-256", said)));
};

const lines = new Map<string, Promise<unknown>>();

// Not the line of what is saved: closing Tisty waits for that one, and never for a read.
const inTurn = <T>(plugin: string, run: () => Promise<T>): Promise<T> => {
  const mine = (lines.get(plugin) ?? Promise.resolve()).then(run);
  const last = mine.catch(() => undefined);
  lines.set(plugin, last);
  void last.then(() => {
    if (lines.get(plugin) === last) lines.delete(plugin);
  });
  return mine;
};

// What it may read changed as it was read, so that answer is no longer the one: it is read again.
class Overtaken extends BridgeRefusal {
  constructor() {
    super("busy");
  }
}

interface Told {
  readonly kind: "whole" | "more";
  readonly value: unknown;
}

interface Watch {
  readonly name: string;
  readonly key: string;
  readonly method: string;
  readonly args: unknown;
  wakes: ReadonlySet<string>;
  // The next answer is told whatever the page heard last: it may not have heard it.
  afresh: boolean;
  // What the window finishes itself is told apart here, since Rust never sees it whole.
  finished: boolean;
  heard: string | undefined;
  moved: boolean;
  telling: boolean;
  // What the plugin may read changed since this was judged.
  reached: boolean;
  gone: boolean;
  // How many times in a row the page answered with an error of its own.
  refused: number;
  call: string | undefined;
  // The page knows it by its name already.
  named: boolean;
  // What was read as its reach moved, and is told only if it may still be read.
  held: Told | undefined;
  // Ends whatever it waits for between two reads.
  hurries: () => void;
}

const waits = (one: Watch, ms: number) =>
  new Promise<void>((done) => {
    const late = setTimeout(done, ms);
    one.hurries = () => {
      clearTimeout(late);
      done();
    };
  });

/** What a page watches: it is read again when it moves, judged by Rust each time, and let go of with the page. */
export function watches(
  plugin: string,
  { methods }: Pick<Wiring, "methods">,
  page: () => Asked,
  finishes: Finishes,
): { methods: Methods; stop: () => void } {
  const all = new Map<string, Watch>();
  let names = 0;
  let stopped = false;
  let deaf: Promise<() => void> | null = null;
  let unlook = () => {};

  const moved: Listener = (area, whose) => {
    if (whose !== null && whose !== plugin) return;
    for (const one of all.values()) {
      if (area === REACH) one.reached = true;
      if (area === REACH || one.wakes.has(area)) wakes(one);
      if (area === REACH) {
        one.hurries();
        void judges(one);
      }
    }
  };

  // Apart from the line of its reads, where a long one of another would make it wait.
  const judges = async (one: Watch) => {
    if (!one.named) return;
    try {
      await pluginWatchJudged(plugin, one.key);
    } catch (error) {
      if (!one.gone && !PASSING.has(refusalOf(error).code)) await ends(one);
    }
  };

  const listens = () => {
    if (deaf) return deaf;
    // Drawn in the colours of the window and with its names, so in others it says something else.
    const again = () => {
      for (const one of all.values()) if (one.finished) wakes(one);
    };
    const both = [onLook(again), onGroups(again)];
    unlook = () => {
      for (const one of both) one();
    };
    const coming = hears(moved);
    deaf = coming;
    coming.catch(() => {
      if (deaf === coming) deaf = null;
    });
    return coming;
  };

  const rests = () => {
    if (all.size > 0) return;
    unlook();
    unlook = () => {};
    void deaf?.then((leaves) => leaves()).catch(() => undefined);
    deaf = null;
  };

  const letGo = (one: Watch) => {
    if (one.gone) return;
    one.gone = true;
    all.delete(one.name);
    one.hurries();
    if (one.call) void pluginCancel(plugin, one.call).catch(() => undefined);
    void pluginUnwatch(plugin, one.key).catch(() => undefined);
    rests();
  };

  // One at a time for each plugin, so what it watches never takes the place of what it asks for.
  const reads = (one: Watch): Promise<Told | null> =>
    inTurn(plugin, async () => {
      if (one.gone) return null;
      const call = callToken();
      one.call = call;
      const late = setTimeout(
        () => void pluginCancel(plugin, call).catch(() => undefined),
        READ_WITHIN_MS,
      );
      let answered = false;
      const afresh = one.afresh;
      try {
        // Asked for again while this is read, it is for the next one.
        one.afresh = false;
        one.moved = false;
        one.reached = false;
        const fresh = await pluginWatched(plugin, one.key, call, afresh || one.finished);
        const said = fresh ?? one.held;
        const joins = fresh?.kind === "more" && one.held !== undefined;
        one.held = undefined;
        answered = true;
        if (joins) throw new Overtaken();
        if (!said) return null;
        const value = await finishes(plugin, one.method, said.value, one.args);
        const drawn = value !== said.value || one.finished;
        const now = drawn ? await digest(value) : undefined;
        if (one.reached) {
          one.held = said;
          throw new Overtaken();
        }
        if (said.kind === "more" && one.afresh) throw new Overtaken();
        if (!drawn) return said;
        one.finished = true;
        if (now === one.heard) return null;
        one.heard = now;
        return { kind: "whole", value };
      } catch (error) {
        // Refused before it was read, what the page heard last still stands: said again, it would tell that something else moved.
        if (answered && !one.held) rehears(one);
        if (!answered && afresh) one.afresh = true;
        throw error instanceof BridgeRefusal ? error : refusalOf(error);
      } finally {
        clearTimeout(late);
        one.call = undefined;
      }
    });

  const readsFirst = async (one: Watch): Promise<Told | null> => {
    for (;;) {
      try {
        return await reads(one);
      } catch (error) {
        if (!(error instanceof Overtaken) || one.gone) throw error;
      }
    }
  };

  const rehears = (one: Watch) => {
    one.afresh = true;
    one.heard = undefined;
  };

  // How long until it is told again, or nothing when the page failed too many times: then the next change brings it whole.
  const insists = (one: Watch, why: Refusal): number | undefined => {
    rehears(one);
    if (why === "busy") return AGAIN_MS;
    if (one.refused >= MOST_REFUSED) {
      one.refused = 0;
      return undefined;
    }
    one.refused += 1;
    return AGAIN_MS * 2 ** (one.refused - 1);
  };

  const tells = async (one: Watch, said: Told | { kind: "over"; value: null }) => {
    let left = false;
    // Refused once nobody waits for it, it was not heard either.
    const missed = (why: Refusal) => {
      if (!left || one.gone || page().stopped || why === "timeout") return;
      if (insists(one, why) !== undefined) wakes(one);
    };
    let late = (_?: BridgeRefusal) => {};
    const answered = new Promise<BridgeRefusal | undefined>((done) => {
      late = (why) => {
        if (why) missed(why.code);
        else one.refused = 0;
        done(why);
      };
    });
    try {
      const args = { watch: one.name, kind: said.kind, value: said.value };
      const heard = page().call(CHANGED_METHOD, args, HEARD_WITHIN_MS, late, LONGEST_TOLD);
      // What it may read changed: it hears of that without waiting for it to be done with this.
      const hurried = new Promise<void>((done) => {
        one.hurries = () => {
          left = true;
          done();
        };
      });
      heard.then(
        () => {
          one.refused = 0;
        },
        (error: unknown) => missed(refusalIn(error)),
      );
      await Promise.race([heard, hurried]);
    } catch (error) {
      let why = refusalIn(error);
      if (why === "timeout") {
        // It has it, and is slow: nothing else is told until it is done with it, or long after.
        const slept = waits(one, MOST_APART_MS).then(() => "slept" as const);
        const came = await Promise.race([answered, slept]);
        left = came === "slept";
        if (came === undefined || came === "slept") return;
        why = came.code;
      }
      if (why === "too-big") throw error;
      if (page().stopped) return;
      const rest = insists(one, why);
      if (rest === undefined) return;
      one.moved = true;
      await waits(one, rest);
    }
  };

  const ends = async (one: Watch) => {
    letGo(one);
    one.refused = 0;
    do {
      one.moved = false;
      if (page().stopped) return;
      await tells(one, { kind: "over", value: null }).catch(() => undefined);
    } while (one.moved);
  };

  const follows = async (one: Watch, first?: Told | null) => {
    if (one.telling) return;
    one.telling = true;
    let missed = 0;
    try {
      if (first && one.reached) rehears(one);
      else if (first && !one.gone) await tells(one, first);
      while (one.moved && !one.gone) {
        const from = performance.now();
        let rest = APART_MS;
        try {
          const said = await reads(one);
          missed = 0;
          rest = Math.min(Math.max(APART_MS, REST * (performance.now() - from)), MOST_APART_MS);
          if (said && !one.gone) await tells(one, said);
        } catch (error) {
          if (one.gone) return;
          if (!(error instanceof BridgeRefusal) || !PASSING.has(error.code)) return void ends(one);
          one.moved = true;
          rest = Math.min(AGAIN_MS * 2 ** missed, MOST_APART_MS);
          missed += 1;
        }
        if (!one.reached) await waits(one, rest);
      }
    } finally {
      one.telling = false;
    }
  };

  const wakes = (one: Watch) => {
    one.moved = true;
    void follows(one);
  };

  const watch = async (asked: unknown, signal?: AbortSignal) => {
    const { method, args = {} } = argued(asked, ["method", "args"]);
    if (typeof method !== "string") throw new BridgeRefusal("invalid");
    if (!Object.prototype.hasOwnProperty.call(methods, method)) throw new BridgeRefusal("unfit");
    if (stopped || all.size >= MOST_WATCHED) throw new BridgeRefusal("full");
    names += 1;
    const one: Watch = {
      name: `w-${names}`,
      key: callToken(),
      method,
      args,
      wakes: new Set(),
      afresh: true,
      finished: false,
      heard: undefined,
      moved: false,
      telling: true,
      gone: false,
      refused: 0,
      reached: false,
      call: undefined,
      named: false,
      held: undefined,
      hurries: () => {},
    };
    all.set(one.name, one);
    const left = () => letGo(one);
    signal?.addEventListener("abort", left, { once: true });
    try {
      // Heard before it is read, so nothing that moves in between is missed.
      await listens();
      one.wakes = new Set(await pluginWatch(plugin, one.key, method, args).catch(refuses));
      if (one.gone || stopped) throw new BridgeRefusal("stopped");
      const first = await readsFirst(one);
      if (one.gone || stopped) throw new BridgeRefusal("stopped");
      // Told right after the page has its name, and before anything that came since.
      setTimeout(() => {
        one.telling = false;
        one.named = true;
        void follows(one, first).catch(() => ends(one));
      }, 0);
      return { watch: one.name };
    } catch (error) {
      one.gone = false;
      letGo(one);
      throw error;
    } finally {
      signal?.removeEventListener("abort", left);
    }
  };

  const drop = async (asked: unknown) => {
    const { watch: name } = argued(asked, ["watch"]);
    if (typeof name !== "string") throw new BridgeRefusal("invalid");
    const one = all.get(name);
    if (one) letGo(one);
    return null;
  };

  const free = { permission: "", free: true as const, waits: true as const };
  return {
    methods: {
      [WATCH_METHOD]: { ...free, within: READ_WITHIN_MS, run: watch },
      [DROP_METHOD]: { ...free, run: drop },
    },
    stop: () => {
      stopped = true;
      for (const one of [...all.values()]) letGo(one);
      rests();
    },
  };
}

const refusalIn = (error: unknown): Refusal =>
  error instanceof BridgeRefusal ? error.code : "failed";

function refuses(error: unknown): never {
  throw refusalOf(error);
}

/** Its calls belong to one page and end with it, so `mountPlugin` gives them to each: there is none for the whole window. */
export const live: Family = () => ({});
