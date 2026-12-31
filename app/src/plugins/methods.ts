import type { DocDrawn } from "tisty-api";
import type { OpenPlugin } from "../api/pluginOpened";
import { callToken, type HandAt, pluginCall, pluginCancel, pluginSend } from "../api/plugins";
import { PLUGIN_API_NEXT } from "../featureFlags";
import { withOwn } from "./agentsOwn";
import { withFresh } from "./agentsSeen";
import { asideSaid, filesSaid } from "./filesSaid";
import type { Gesture, Hand } from "./gesture";
import { type Method, type Methods, PAGE_GONE, type Typed, type Waiting } from "./kept/method";
import { BridgeRefusal } from "./kept/refusal";
import { withLeft } from "./leftShort";
import { seen } from "./linksSeen";
import type { FileRead, Refusal, TextDrawn } from "./next/types";
import { drawnHere, fileDrawn } from "./pictured";
import type { Reason } from "./saying";
import { DOORS, NUMBERS } from "./served";

export const READS = {
  "tasks.list": "tasks.read",
  "tasks.get": "tasks.read",
  "tasks.listLists": "tasks.read",
  "docs.list": "docs.read",
  "docs.listFolders": "docs.read",
  "docs.get": "docs.read",
  "docs.listEntries": "docs.read",
  "docs.draw": "docs.read",
  "tasks.search": "tasks.read",
  "docs.search": "docs.read",
  "docs.listBlocks": "docs.read",
  "links.getNetwork": "links.read",
  "links.getCard": "links.read",
  "links.getFile": "links.read",
  "links.getPreview": "links.read",
  "platform.listWsl": "platform.wsl",
  "sync.check": "sync.read",
  "settings.get": "settings.own",
  "linked.list": "linked.read",
  "linked.get": "linked.read",
  "tasks.listRecords": "tasks.journal",
  "tasks.listNotes": "tasks.journal",
  "agents.listSessions": "agents.sessions",
  "agents.check": "agents.read",
  "agents.list": "agents.read",
  "agents.listDrafts": "agents.read",
  "agents.getWaiting": "agents.read",
  "agents.getReaders": "agents.read",
  "agents.planSkill": "agents.read",
  "agents.getMeters": "agents.read",
  "agents.get": "agents.read",
  "agents.getDiff": "agents.resolve",
  "agents.getChanges": "agents.resolve",
  "agents.getCopy": "agents.resolve",
  "agents.listHooks": "agents.hooks",
  "agents.getHook": "agents.hooks",
} as const;

const waits = (name: string) =>
  PLUGIN_API_NEXT &&
  (name in READS || name === "store.get" || name === "store.list" || DOORS[name]?.does === "reads");

export const DRAWS = "docs.draw";
export const DRAWS_TEXT = "texts.draw";
export const HOLD_METHOD = "drafts.hold";

export const LONGEST_BOUNDED_IN_RUST = 32_000_000;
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

// Rust gives a request less than this once it goes, so one that takes longer is on screen, waiting for the person.
export const SENT_WITHIN_MS = 9_000;

const LOOKS_AGAIN_MS = 1_000;

export const shown = <T>(asked: Promise<T>, waiting: Waiting): Promise<T> => {
  const late = setTimeout(() => void waiting(asked).catch(() => undefined), SENT_WITHIN_MS);
  return asked.finally(() => clearTimeout(late));
};

const rest = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

const isAskedOf = (plugin: string) =>
  pluginSend().then(
    (now) => now?.plugin.id === plugin,
    () => false,
  );

// One that said it waits long may be only waiting, and then the page is as answerable as ever: Rust is asked which it is.
const shownMeanwhile = <T>(plugin: string, asked: Promise<T>, waiting: Waiting): Promise<T> => {
  let over = false;
  const ends = () => {
    over = true;
  };
  const read = async () => {
    while (!over && (await isAskedOf(plugin))) await rest(LOOKS_AGAIN_MS);
  };
  const looks = async () => {
    while (!over) {
      await rest(LOOKS_AGAIN_MS);
      if (!over && (await isAskedOf(plugin))) await waiting(read());
    }
  };
  void looks();
  return asked.finally(ends);
};

const waitsLong = (args: unknown): boolean =>
  typeof (args as { waitSeconds?: unknown } | null)?.waitSeconds === "number";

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

// The plugin's own store: written by Tisty in Rust, so these too are only passed along.
export const KEEPS = {
  "store.get": "store.own",
  "store.set": "store.own",
  "store.delete": "store.own",
  "store.list": "store.own",
} as const;

// Sent by Tisty in Rust, only to the hosts approved and the sites the person gave: no plugin's frame reaches the network itself.
export const SENDS = {
  "network.fetch": "network.fetch",
} as const;

// Written by Tisty in Rust as this computer's agent, held to its door; the person is told of each.
export const WRITES = {
  "tasks.create": "tasks.write",
  "tasks.addNote": "tasks.write",
} as const;

export const LINKED = ["linked.status", "linked.read", "linked.write", "linked.resolve"] as const;

export const linkedOf = ({ granted, off }: Pick<OpenPlugin, "granted" | "off">) =>
  LINKED.find((one) => granted.includes(one)) ??
  LINKED.find((one) => off?.some(({ id }) => id === one)) ??
  LINKED[0];

export const DRAFTS = {
  "docs.update": "docs.write",
  "docs.append": "docs.write",
  "docs.addEntry": "docs.write",
  "docs.create": "docs.write",
  "docs.unflag": "docs.write",
  "docs.moveEntry": "docs.write",
  "docs.updateEntry": "docs.write",
} as const;

// What a plugin shows of its own entries, held by Tisty in Rust and drawn by the window.
export const SHOWS = {
  "ui.setItems": "ui.bars",
  "tree.show": "ui.trees",
} as const;

const KEPT_BY_HAND: readonly string[] = ["store.set", "store.delete"];

export const writes = (name: string): boolean =>
  name in WRITES || name in DRAFTS || KEPT_BY_HAND.includes(name) || DOORS[name]?.does === "writes";

// Rust answers calls side by side, so two sent together could end with the older one written last.
const lineOf = (plugin: string, name: string): string | undefined =>
  writes(name) || name.startsWith("store.") ? `plugin ${plugin} ${name.split(".")[0]}` : undefined;

const isRefusal = (word: unknown): word is Refusal =>
  typeof word === "string" && Object.prototype.hasOwnProperty.call(NUMBERS, word);

type Said = { code: number; message: unknown; data?: object; reason?: Reason };

const isSaid = (error: unknown): error is Said =>
  typeof error === "object" && typeof (error as Said | null)?.code === "number";

export function refusalOf(error: unknown): BridgeRefusal {
  if (isRefusal(error)) return new BridgeRefusal(error);
  if (!isSaid(error) || !isRefusal(error.message)) return new BridgeRefusal("failed");
  return new BridgeRefusal(error.message, { data: error.data, reason: error.reason });
}

export function refused(error: unknown): never {
  throw refusalOf(error);
}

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
  const { entriesDrawn, textDrawn } = await import("./entriesDrawn");
  if (name === DRAWS_TEXT)
    return textDrawn(value as TextDrawn, (args as { text: string }).text, plugin);
  return entriesDrawn(value as DocDrawn, (args as { id: string }).id, plugin);
};

/** What Rust answered as the plugin gets it. */
export const brought = async (plugin: string, name: string, value: unknown, args: unknown) =>
  seen(name, await finished(plugin, name, value, args));

export function called(
  plugin: string,
  name: string,
  args: unknown,
  signal?: AbortSignal,
  hand?: HandAt,
  page?: string,
) {
  const call = callToken();
  const stop = () => {
    // What was asked to be written before the person left the page is still theirs; Rust ends it if the plugin itself goes.
    if (signal?.reason === PAGE_GONE && writes(name)) return;
    void pluginCancel(plugin, call).catch(() => undefined);
  };
  signal?.addEventListener("abort", stop, { once: true });
  const from: [hand?: HandAt, page?: string] = page ? [hand, page] : hand ? [hand] : [];
  return pluginCall(plugin, name, args, call, ...from)
    .then((value) => brought(plugin, name, value, args), refused)
    .finally(() => signal?.removeEventListener("abort", stop));
}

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
        const asked = called(plugin, name, args, signal);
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
              hand ? byHand(plugin, name, args, hand, signal) : called(plugin, name, args, signal),
          },
        ],
      ),
  );

/** One of those, for a family that does more with what Rust says of it. */
export const doorOf = (plugin: string, name: string): Method | undefined => reads(plugin)[name];

const PRESSED = "pressed";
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

/** Whether the same write is to come again: Tisty was busy, or the document they type in moved on under their words. */
export const triesAgain = (error: unknown, kind?: string): boolean =>
  error instanceof BridgeRefusal &&
  (error.code === "busy" || (kind !== PRESSED && error.code === "changed"));

export const handAt = ({ kind, doc }: HandAt): HandAt =>
  doc === undefined ? { kind } : { kind, doc };

const byHand = async (
  plugin: string,
  name: string,
  args: unknown,
  hand: Typed,
  signal?: AbortSignal,
) => {
  const press = await hand;
  try {
    return await called(plugin, name, args, signal, press && handAt(press));
  } catch (error) {
    if (triesAgain(error, press?.kind)) press?.back();
    throw error;
  }
};

/** In a sheet, the writes of its page say what the person did there right before each. */
export function typedIn(methods: Record<string, Method>, at: HandAt, gesture: Gesture): void {
  const hand = async () => {
    const press = await gesture.press();
    return press && { ...press, ...at };
  };
  // What is held is saved with no other press, so each hold spends the one it stands for.
  for (const name of [...Object.keys(DRAFTS), HOLD_METHOD, "docs.removeEntries"])
    if (name in methods) methods[name] = { ...methods[name], hand };
}

export const CHECK_LINKED = "linked.check";

export const checks = (plugin: Pick<OpenPlugin, "id" | "granted" | "off">): Methods => ({
  [CHECK_LINKED]: {
    permission: linkedOf(plugin),
    beside: LINKED,
    run: (args, signal) => called(plugin.id, CHECK_LINKED, args, signal),
  },
});
