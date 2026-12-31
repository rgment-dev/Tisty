import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import type { OpenPlugin } from "../api/pluginOpened";
import {
  type Mounted,
  pluginSheet,
  pluginSheetChoose,
  pluginSheetTold,
  pluginSheetWays,
  type SheetWay,
} from "../api/pluginSheets";
import { t, type Word } from "../locales";
import { readRows } from "./calls/interface/rows";
import { readTrees } from "./calls/interface/trees";
import { offered } from "./kept/offered";
import { official, openPlugins, useHosted } from "./kept/opened";
import { seeAgentsWork } from "./seeingAgentsWork";

/** The folder of the agents, chosen for as a type of document is. Rust names it so too. */
export const FOLDER = "folder:agents";
// The card over a type, chosen for apart from its sheet. Rust names it so too.
const CARD = "card:";

export const isCard = (kind: string): boolean => kind.startsWith(CARD);

const TISTYS: Readonly<Record<string, Word>> = {
  diary: "diary",
  ideas: "brainstorm",
  [FOLDER]: "agentsName",
};

/** The type of document or the folder, whether what is chosen for is its card or itself. */
export const kindNamed = (kind: string): string => {
  const of = isCard(kind) ? kind.slice(CARD.length) : kind;
  return TISTYS[of] ? t(TISTYS[of]) : of;
};

/** What the person reads for no plugin at all: the documents have a common sheet, and the folder and a card have nobody. */
export const plainNamed = (kind: string): string =>
  t(kind === FOLDER || isCard(kind) ? "pluginSheetNobody" : "pluginSheetCommon");

const NONE: readonly SheetWay[] = [];
let ways: readonly SheetWay[] = NONE;
// The open plugins whose ways were last asked for: with others, what is known may not hold.
let readFor: readonly OpenPlugin[] | null = null;
let askedFor: readonly OpenPlugin[] | null = null;
const listeners = new Set<() => void>();

const put = (next: readonly SheetWay[]) => {
  ways = next;
  for (const one of listeners) one();
};

const now = () => ways;
const readNow = () => readFor;

const heard = (changed: () => void) => {
  listeners.add(changed);
  return () => listeners.delete(changed);
};

/** Whether it is known whom the person chose to draw each thing, among these plugins. */
export const useWaysRead = (plugins: readonly OpenPlugin[]): boolean =>
  useSyncExternalStore(heard, readNow, readNow) === plugins;

export const useSheetWays = (): readonly SheetWay[] => useSyncExternalStore(heard, now, now);

export const anySheetWay = (): boolean => ways.length > 0;

const bringSheets = (plugins: readonly OpenPlugin[]): boolean =>
  plugins.some((one) => (offered(one).sheets ?? []).length > 0);

const bringWays = (plugins: readonly OpenPlugin[]): boolean =>
  bringSheets(plugins) ||
  plugins.some((one) => [offered(one).cards, offered(one).trees].some((all) => all?.length));

export async function seeWays(plugins: readonly OpenPlugin[]): Promise<void> {
  const rows = readRows(plugins);
  askedFor = plugins;
  const known = (next: readonly SheetWay[]) => {
    if (askedFor !== plugins) return;
    readFor = plugins;
    put(next);
  };
  if (!bringWays(plugins)) return known(NONE);
  const next = await pluginSheetWays().catch((why) => {
    known(ways);
    throw why;
  });
  known(next);
  for (const { kind, fresh } of next) if (fresh.length === 0) await pluginSheetTold(kind);
  await rows;
}

export const chooseSheet = (kind: string, plugin: string | null): Promise<void> =>
  pluginSheetChoose(kind, plugin)
    .then(put)
    .then(async () => {
      if (kind === FOLDER) await Promise.all([readTrees(), seeAgentsWork()]);
      else await readRows(openPlugins());
    });

export const settleSheet = (kind: string): Promise<void> =>
  pluginSheetTold(kind).then(() =>
    put(ways.map((one) => (one.kind === kind ? { ...one, fresh: [] } : one))),
  );

export const holderOf = (kind: string, among = ways): string | undefined =>
  among.find((one) => one.kind === kind)?.plugin;

/** Whether the person chose for it, even if it was nobody. */
export const settledOn = (kind: string, among = ways): boolean =>
  among.some((one) => one.kind === kind);

/** The plugins that keep a folder as things stand: the one Rust says, or Tisty's own until it is known. */
export const keepersOf = (
  kind: string,
  plugins: readonly OpenPlugin[],
  among = ways,
): readonly OpenPlugin[] => {
  const holder = holderOf(kind, among);
  if (!holder && settledOn(kind, among)) return [];
  return plugins.filter((one) => (holder ? one.id === holder : official(one)));
};

let plainNow: ReadonlySet<string> = new Set();

/** Whether the person asked to see it as Markdown, over whatever would draw it. */
export const seenPlain = (file: string): boolean => plainNow.has(file);

interface Here {
  readonly mounted: Mounted | null;
  readonly waiting: boolean;
  readonly plain: boolean;
  /** Whether the person asked to see it as Markdown, whoever would draw it. */
  readonly asked: boolean;
  readonly sees: (file: string) => boolean;
  readonly turn: (plain: boolean) => void;
}

export function useSheetHere(file: string | undefined, stamp: string): Here {
  const { plugins } = useHosted();
  const chosen = useSheetWays();
  const any = file !== undefined && bringSheets(plugins);
  const [held, setHeld] = useState<{ file: string; mounted: Mounted | null } | null>(null);
  const [plainly, setPlainly] = useState<ReadonlySet<string>>(() => new Set());
  useEffect(() => {
    if (!any || file === undefined) return;
    let live = true;
    const answer = (mounted: Mounted | null) => {
      if (live) setHeld({ file, mounted });
    };
    pluginSheet(file).then(answer, () => answer(null));
    return () => {
      live = false;
    };
  }, [any, file, stamp, plugins, chosen]);
  useEffect(() => {
    plainNow = plainly;
    return () => {
      plainNow = new Set();
    };
  }, [plainly]);
  const turn = useCallback(
    (plain: boolean) => {
      if (file === undefined) return;
      setPlainly((was) => {
        const next = new Set(was);
        if (plain) next.add(file);
        else next.delete(file);
        return next;
      });
    },
    [file],
  );
  const answered = held !== null && held.file === file;
  const mounted = any && answered ? held.mounted : null;
  return {
    mounted,
    waiting: any && !answered,
    plain: mounted !== null && file !== undefined && plainly.has(file),
    asked: file !== undefined && plainly.has(file),
    sees: (one) => plainly.has(one),
    turn,
  };
}
