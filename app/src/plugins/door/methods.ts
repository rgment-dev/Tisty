import type { DocDrawn } from "tisty-api";
import type { HandAt } from "../../api/plugins";
import { PLUGIN_API_NEXT } from "../../featureFlags";
import { withLeft } from "../asking/leftShort";
import { withOwn } from "../calls/agents/agentsOwn";
import { withFresh } from "../calls/agents/agentsSeen";
import { drawnHere, fileDrawn } from "../calls/blocks/pictured";
import { holdsWords } from "../calls/drafts/drafts";
import { asideSaid, filesSaid } from "../calls/files/filesSaid";
import type { Wiring } from "../kept/bridge";
import { called } from "../kept/called";
import type { Hand } from "../kept/gesture";
import { handAt, PRESSED, triesAgain } from "../kept/hand";
import {
  type Finishes,
  LONGEST_BOUNDED_IN_RUST,
  type Method,
  type Methods,
  type Typed,
} from "../kept/method";
import {
  DRAFTS,
  DRAWS,
  DRAWS_TEXT,
  HOLD_METHOD,
  KEEPS,
  READS,
  SENDS,
  SHOWS,
  WRITES,
  writes,
} from "../kept/methodPermissions";
import { DOORS } from "../kept/served";
import { shown, shownMeanwhile, waitsLong } from "../kept/shown";
import type { FileRead, TextDrawn } from "../kept/types";
import { seen } from "../linksSeen";

const waits = (name: string) =>
  PLUGIN_API_NEXT &&
  (name in READS || name === "store.get" || name === "store.list" || DOORS[name]?.does === "reads");

const LONGEST_ANSWER: Readonly<Record<string, number>> = {
  "links.getNetwork": LONGEST_BOUNDED_IN_RUST,
  "links.getPreview": LONGEST_BOUNDED_IN_RUST,
  "docs.draw": LONGEST_BOUNDED_IN_RUST,
  ...(PLUGIN_API_NEXT && { "network.fetch": LONGEST_BOUNDED_IN_RUST }),
  [DRAWS_TEXT]: LONGEST_BOUNDED_IN_RUST,
};

// Photos reduced and blocks drawn by other plugins: more than a call that only reads.
const WITHIN: Readonly<Record<string, number>> = {
  [DRAWS]: 30_000,
  [DRAWS_TEXT]: 30_000,
  ...(PLUGIN_API_NEXT && { "network.fetch": 86_400_000 }),
};

const BESIDE: Readonly<Record<string, readonly string[]>> = {
  "docs.list": ["docs.private"],
  "docs.get": ["docs.private"],
  "docs.listEntries": ["docs.private"],
  "docs.draw": ["docs.private"],
  "docs.listFolders": ["docs.private"],
  "docs.search": ["docs.private"],
  "docs.listBlocks": ["docs.private"],
  "ui.setItems": ["ui.views", "ui.sheets", "ui.sheets-others"],
  // `docs.add` touches nothing already written, and with only what travels a plugin still keeps and reads that.
  ...(PLUGIN_API_NEXT && {
    "docs.append": ["docs.add"],
    "docs.addEntry": ["docs.add"],
    "docs.create": ["docs.add"],
    "store.get": ["store.synced"],
    "store.set": ["store.synced"],
    "store.delete": ["store.synced"],
    "store.list": ["store.synced"],
    "network.fetch": ["network.site", "network.local", "network.signIn"],
  }),
};

// Rust answers calls side by side, so two sent together could end with the older one written last.
const lineOf = (plugin: string, name: string): string | undefined =>
  writes(name) || name.startsWith("store.") ? `plugin ${plugin} ${name.split(".")[0]}` : undefined;

// What Rust cannot draw is finished by this window, on its way to the plugin.
const finished = async (
  plugin: string,
  name: string,
  value: unknown,
  args: unknown,
): Promise<unknown> => {
  if (name === "links.getPreview") return drawnHere(value);
  if (name === "files.list") return filesSaid(value);
  if (name === "files.listAside") return asideSaid(value);
  if (name === "files.read") return fileDrawn(value as FileRead);
  if (name === "agents.getReaders") return withLeft(value);
  if (name === "agents.getWaiting") return withFresh(value);
  if (name === "agents.check") return withOwn(value);
  if (name !== DRAWS && name !== DRAWS_TEXT) return value;
  // Brought only by who asks: it takes the pages of other plugins, which come back here for what they may call.
  const { entriesDrawn, textDrawn } = await import("../entriesDrawn");
  if (name === DRAWS_TEXT)
    return textDrawn(value as TextDrawn, (args as { text: string }).text, plugin);
  return entriesDrawn(value as DocDrawn, (args as { id: string }).id, plugin);
};

/** What Rust answered as the plugin gets it. */
export const brought: Finishes = async (plugin, name, value, args) =>
  seen(name, await finished(plugin, name, value, args));

/** Asks Rust and finishes what it answered. */
export const callFinished = (
  plugin: string,
  name: string,
  args: unknown,
  signal?: AbortSignal,
  hand?: HandAt,
) => called(plugin, name, args, signal, hand).then((value) => brought(plugin, name, value, args));

// Reach is judged in Rust on what it loads, so these grants carry no `within` of their own.
// With the hand of the page they are for, those that change with it are told of it.
export function reads(plugin: string, hand?: Hand): Methods {
  const methods: Record<string, Methods[string]> = {};
  const all = { ...READS, ...KEEPS, ...SENDS, ...WRITES, ...DRAFTS, ...SHOWS };
  for (const [name, permission] of Object.entries(all)) {
    methods[name] = {
      permission,
      beside: BESIDE[name],
      line: lineOf(plugin, name),
      ...(writes(name) && { lasting: true as const }),
      ...(waits(name) && { waits: true as const }),
      longestAnswer: LONGEST_ANSWER[name],
      within: WITHIN[name],
      run: (args, signal, waiting, hand) => {
        if (hand) return byHand(plugin, name, args, hand, signal);
        const asked = callFinished(plugin, name, args, signal);
        if (!PLUGIN_API_NEXT || !(name in SENDS) || !waiting) return asked;
        return waitsLong(args) ? shownMeanwhile(plugin, asked, waiting) : shown(asked, waiting);
      },
    };
  }
  const next = opened(plugin);
  return { ...methods, ...next, ...(hand && pressed(next, hand)) };
}

// What the next minor adds goes to Rust as it comes, but for what asks the person: only its family, in `next/`, answers that.
const opened = (plugin: string): Methods =>
  Object.fromEntries(
    Object.entries(DOORS)
      .filter(([, { does }]) => does !== "asks")
      .map(
        ([
          name,
          {
            any: [permission = "", ...beside],
            does,
          },
        ]): [string, Method] => [
          name,
          {
            permission,
            beside,
            line: lineOf(plugin, name),
            ...(permission === "" && { free: true as const }),
            ...(does === "writes" && { lasting: true as const }),
            ...(does === "reads" && { waits: true as const }),
            longestAnswer: LONGEST_ANSWER[name],
            within: WITHIN[name],
            run: (args: unknown, signal?: AbortSignal, _waiting?: unknown, hand?: Typed) =>
              hand
                ? byHand(plugin, name, args, hand, signal)
                : callFinished(plugin, name, args, signal),
          },
        ],
      ),
  );

/** One of those, for a family that does more with what Rust says of it. */
export const doorOf = (plugin: string, name: string): Method | undefined => reads(plugin)[name];

// The writes of the next minor that change with what the person did right before them, each of which spends it.
const PRESSED_WITH: readonly string[] = ["tasks.update", "tasks.close"];

const pressed = (methods: Methods, hand: Hand): Methods => {
  const press = async () => {
    const one = await hand.press();
    return one && { ...one, kind: PRESSED };
  };
  return Object.fromEntries(
    PRESSED_WITH.filter((name) => name in methods).map((name) => [
      name,
      { ...methods[name], hand: press },
    ]),
  );
};

const byHand = async (
  plugin: string,
  name: string,
  args: unknown,
  hand: Typed,
  signal?: AbortSignal,
) => {
  const press = await hand;
  try {
    return await callFinished(plugin, name, args, signal, press && handAt(press));
  } catch (error) {
    if (triesAgain(error, press?.kind)) press?.back();
    throw error;
  }
};

/** Only a page that may hold words for the person keeps and hears of them. */
export const wordsHeld = (plugin: string, wiring: Wiring) =>
  HOLD_METHOD in wiring.methods ? holdsWords(plugin, wiring) : undefined;
