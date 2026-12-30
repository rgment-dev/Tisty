import { callToken, pluginPageGone } from "../../api/plugins";
import type { Method, Methods, Wiring } from "../bridge";
import { called, HOLD_METHOD } from "../methods";
import type { Family } from "./family";
import type { DraftCard, Settled } from "./types";

export const drafts: Family = () => ({});

const SAVE = "drafts.save";
const DROP = "drafts.drop";
const OF_DRAFTS = /^drafts\./;

/** What a page holds for the person: each of its calls says which page it is, and Tisty hears when it is gone. */
export function holdsWords(
  plugin: string,
  { methods, onHeld }: Pick<Wiring, "methods" | "onHeld">,
): {
  methods: Methods;
  lined: (work: Promise<unknown>, method: string) => void;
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
  const mine = Object.entries(methods).filter(([name]) => OF_DRAFTS.test(name));
  const says = ([name, method]: [string, Method]): [string, Method] => [
    name,
    {
      ...method,
      run: async (args, signal, _waiting, hand) => {
        const typed = await hand;
        const value = await follows(called(plugin, name, args, signal, typed?.kind, page));
        await onHeld?.(name, args, value);
        return value;
      },
    },
  ];
  return {
    methods: Object.fromEntries(mine.map(says)),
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
  readonly landed: (words: string) => void;
}

/** In the window of a block, what is held for it is what the window says is not saved. */
export function holdsBlock({ holding, landed }: Block): NonNullable<Wiring["onHeld"]> {
  const held = new Map<string, string>();
  return async (method, args, value) => {
    if (method === HOLD_METHOD) {
      const { draft, text, to, whenClosed } = value as DraftCard;
      if (!("block" in to)) return;
      held.set(draft, text);
      await holding(whenClosed === "ask" ? text : null);
      return;
    }
    const { draft } = args as { draft: string };
    const text = held.get(draft);
    if (text === undefined) return;
    if (method === SAVE && (value as Settled).answer === "done") landed(text);
    else if (method !== DROP) return;
    held.delete(draft);
    await holding(null);
  };
}
