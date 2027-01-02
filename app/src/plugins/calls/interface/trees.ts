import { useEffect, useMemo, useSyncExternalStore } from "react";
import type { PluginTree } from "tisty-api";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { type Apart, pluginTrees, type TreeStanding } from "../../../api/pluginTrees";
import { offered } from "../../kept/offered";
import { useHosted } from "../../kept/opened";
import { AGENTS_AT, type FolderPlace } from "../../kept/stands";
import { commandSaid } from "./pluginChoices";

const NONE: readonly TreeStanding[] = [];
const ANSWERS_WITHIN_MS = 15_000;

let standing = NONE;
let reading: Promise<void> | undefined;
let again = false;
let asked = 0;
let heard = 0;
const listeners = new Set<() => void>();

// Rust keeps the last tree of each plugin and judges it again at each read. What changes meanwhile is asked for once more
// when it ends, however many times it changed.
export function readTrees(): Promise<void> {
  again = true;
  reading ??= readWhileAsked();
  return reading;
}

async function readWhileAsked(): Promise<void> {
  try {
    while (again) {
      again = false;
      await answered();
    }
  } finally {
    reading = undefined;
  }
}

// One that never comes would keep every later one waiting. One that is only late still counts, unless a newer one came.
async function answered(): Promise<void> {
  asked += 1;
  const mine = asked;
  let late: ReturnType<typeof setTimeout> | undefined;
  const never = new Promise<void>((done) => {
    late = setTimeout(done, ANSWERS_WITHIN_MS);
  });
  const said = pluginTrees()
    .catch(() => null)
    .then((trees) => {
      if (mine < heard) return;
      heard = mine;
      told(trees);
    });
  await Promise.race([said, never]).finally(() => clearTimeout(late));
}

function told(said: TreeStanding[] | null): void {
  if (!Array.isArray(said)) return;
  if (said.length === 0 && standing.length === 0) return;
  standing = said.length > 0 ? said : NONE;
  for (const one of listeners) one();
}

const useStanding = (): readonly TreeStanding[] =>
  useSyncExternalStore(
    (changed) => {
      listeners.add(changed);
      return () => listeners.delete(changed);
    },
    () => standing,
  );

export interface TreeShown {
  readonly plugin: OpenPlugin;
  readonly tree: PluginTree;
  readonly rows: TreeStanding["rows"];
  readonly unsure: ReadonlySet<string>;
  readonly asks: boolean;
  readonly apart: ReadonlyMap<string, Apart>;
}

const NO_TREES: ReadonlyMap<FolderPlace, TreeShown> = new Map();

/** The rows plugins put in each folder they show; without them, its documents are drawn in their folders. */
export function useTrees(papers: unknown): ReadonlyMap<FolderPlace, TreeShown> {
  const all = useStanding();
  const { plugins } = useHosted();
  const held = all.length > 0;
  // What a plugin may read, and whether what it told still holds, changes with the documents.
  // biome-ignore lint/correctness/useExhaustiveDependencies: asked again for each change of the documents, not read here
  useEffect(() => {
    if (held) void readTrees();
  }, [held, papers]);
  return useMemo(() => {
    const shown = all.flatMap((said): [FolderPlace, TreeShown][] => {
      const plugin = plugins.find((one) => one.id === said.plugin);
      const tree = plugin && offered(plugin).trees?.find((one) => one.id === said.tree);
      if (!plugin || !tree) return [];
      const { rows, folder = AGENTS_AT, unsure, asks = false, apart = {} } = said;
      const shown = { plugin, tree, rows, asks, unsure: new Set(unsure) };
      return [[folder, { ...shown, apart: new Map(Object.entries(apart)) }]];
    });
    return shown.length > 0 ? new Map(shown) : NO_TREES;
  }, [all, plugins]);
}

export const mayAdd = ({ plugin }: TreeShown): boolean => plugin.granted.includes("ui.commands");

export const runAdd = (
  { plugin }: TreeShown,
  command: string,
  choice: string | undefined,
  failWith: (text: string) => void,
): void => commandSaid(plugin, choice === undefined ? { command } : { command, choice }, failWith);
