import { callToken, pluginPageGone, pluginPageRead } from "../../api/plugins";
import type { Bridge, Method, Methods, Wiring } from "../bridge";
import { called, HOLD_METHOD, handAt, triesAgain } from "../methods";
import { wasStopped } from "../unlanded";
import type { Family } from "./family";
import type { DraftCard, DraftsGetArgs, DraftsHoldArgs, ListOfDraftCard, Settled } from "./types";

export const drafts: Family = () => ({});

const SAVE = "drafts.save";
const DROP = "drafts.drop";
const GET = "drafts.get";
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
  { methods, onHeld, onUnheld }: Pick<Wiring, "methods" | "onHeld" | "onUnheld">,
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
        const value = await follows(work).catch(async (error: unknown) => {
          if (triesAgain(error)) typed?.back();
          // With its page stopped, whoever tells the person of what was left has the words.
          if (!wasStopped(error)) await onUnheld?.(name, args);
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
export function holdsBlock({ holding, lacks, landed }: Block): {
  readonly onHeld: NonNullable<Wiring["onHeld"]>;
  readonly onUnheld: NonNullable<Wiring["onUnheld"]>;
  /** The block says these words by now, whoever wrote them. */
  readonly wrote: (words: string) => Promise<void>;
} {
  const held = new Map<string, string>();
  // Words Tisty would not hold: with no other copy, the window asks whatever the page wanted.
  let unheld: string | null = null;
  // Only what this asked for is let go of here: the page may hold words of its own too.
  let asks = false;
  const asking = async (words: string | null) => {
    if (words === null && !asks) return;
    asks = words !== null;
    await holding(words);
  };
  const onHeld = async (method: string, args: unknown, value: unknown) => {
    if (method === GET) {
      const { items } = value as ListOfDraftCard;
      // One left from another time is saved or let go of by its name too.
      for (const { draft, text, to } of items)
        if ("block" in to && !held.has(draft)) held.set(draft, text);
      if (unheld === null && (args as DraftsGetArgs).of === undefined)
        lacks(items.some(({ to }) => "block" in to));
      return;
    }
    if (method === HOLD_METHOD) {
      const { draft, text, to, whenClosed } = value as DraftCard;
      if (!("block" in to)) return;
      held.set(draft, text);
      unheld = null;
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
    // What it would not hold went nowhere with an older draft that was saved.
    if (method === DROP || unheld === text) unheld = null;
    await asking(unheld);
    lacks(unheld !== null);
  };
  return {
    onHeld,
    onUnheld: async (method, args) => {
      if (method !== HOLD_METHOD) return;
      const { text, to } = (args ?? {}) as Partial<DraftsHoldArgs>;
      if (typeof text !== "string" || !to || !("block" in to)) return;
      unheld = text;
      await asking(text);
      lacks(true);
    },
    wrote: async (words) => {
      if (unheld !== words) return;
      unheld = null;
      await asking(null);
      lacks(false);
    },
  };
}
