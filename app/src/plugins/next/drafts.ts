import { callToken, pluginPageGone, pluginPageRead } from "../../api/plugins";
import type { Bridge, Method, Methods, Wiring } from "../bridge";
import { called, HOLD_METHOD, handAt } from "../methods";
import type { Family } from "./family";
import type { DraftCard, Settled } from "./types";

export const drafts: Family = () => ({});

const SAVE = "drafts.save";
const DROP = "drafts.drop";
const OF_DRAFTS = /^drafts\./;
const READ = "docs.get";

type Asked = Pick<Bridge, "call" | "stopped">;

// Only what says a whole document names it: a list of its entries has a print and no id, and one that does not fit is cut.
const wholeOf = (value: unknown): string | undefined => {
  const { id, print, body, next } = (value ?? {}) as Record<string, unknown>;
  const cut = Boolean(next) || (body as { cut?: unknown } | undefined)?.cut === true;
  return typeof id === "string" && typeof print === "string" && !cut ? print : undefined;
};

/** What a page holds for the person: each of its calls says which page it is, and Tisty hears when it is gone. */
export function holdsWords(
  plugin: string,
  { methods, onHeld }: Pick<Wiring, "methods" | "onHeld">,
): {
  methods: Methods;
  lined: (work: Promise<unknown>, method: string) => void;
  /** The same page, for whoever tells it of a document it may have been writing. */
  hearing: (bridge: Asked) => Asked;
  stop: () => Promise<void>;
} {
  const page = callToken();
  const going = new Set<Promise<unknown>>();
  let asked = false;
  const follows = (work: Promise<unknown>) => {
    asked = true;
    going.add(work);
    const over = () => going.delete(work);
    work.then(over, over);
    return work;
  };
  const reads = async (value: unknown) => {
    const print = wholeOf(value);
    if (asked && print) await pluginPageRead(plugin, page, print).catch(() => undefined);
  };
  const { [READ]: read } = methods;
  const given: Methods = read && {
    [READ]: {
      ...read,
      run: async (...all) => {
        const value = await read.run(...all);
        await reads(value);
        return value;
      },
    },
  };
  const mine = Object.entries(methods).filter(([name]) => OF_DRAFTS.test(name));
  const says = ([name, method]: [string, Method]): [string, Method] => [
    name,
    {
      ...method,
      run: async (args, signal, _waiting, hand) => {
        const typed = await hand;
        const work = called(plugin, name, args, signal, typed && handAt(typed), page);
        const value = await follows(work).catch((error: unknown) => {
          typed?.back();
          throw error;
        });
        await onHeld?.(name, args, value);
        return value;
      },
    },
  ];
  return {
    methods: { ...given, ...Object.fromEntries(mine.map(says)) },
    hearing: (bridge) => ({
      get stopped() {
        return bridge.stopped;
      },
      call: async (method, args, ...rest) => {
        // Said only once the page has it: until then, what it holds is over what it had.
        const answer = await bridge.call(method, args, ...rest);
        await reads((args as { value?: unknown } | undefined)?.value);
        return answer;
      },
    }),
    // One still in line when its page goes is written all the same, and is to be held before the page is said to be gone.
    lined: (work, method) => {
      if (OF_DRAFTS.test(method)) void follows(work);
    },
    stop: async () => {
      if (!asked) return;
      while (going.size > 0) await Promise.allSettled([...going]);
      await pluginPageGone(page).catch(() => undefined);
    },
  };
}

interface Block {
  /** With words that would wait for the person if the window closed now, or null when none do. */
  readonly holding: (words: string | null) => Promise<unknown>;
  /** Whether the document still lacks words that would go in by themselves. */
  readonly lacks: (words: boolean) => void;
  readonly landed: (words: string) => void;
}

/** In the window of a block, what is held for it is what the window says is not saved. */
export function holdsBlock({ holding, lacks, landed }: Block): NonNullable<Wiring["onHeld"]> {
  const held = new Map<string, string>();
  // Only what this asked for is let go of here: the page may hold words of its own too.
  let asks = false;
  const asking = async (words: string | null) => {
    if (words === null && !asks) return;
    asks = words !== null;
    await holding(words);
  };
  return async (method, args, value) => {
    if (method === HOLD_METHOD) {
      const { draft, text, to, whenClosed } = value as DraftCard;
      if (!("block" in to)) return;
      held.set(draft, text);
      await asking(whenClosed === "ask" ? text : null);
      lacks(true);
      return;
    }
    const { draft } = args as { draft: string };
    const text = held.get(draft);
    if (text === undefined) return;
    if (method === SAVE && (value as Settled).answer === "done") landed(text);
    else if (method !== DROP) return;
    held.delete(draft);
    await asking(null);
    lacks(false);
  };
}
