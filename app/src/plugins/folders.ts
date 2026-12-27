import { useMemo, useSyncExternalStore } from "react";
import type { PluginFolder, PluginFolderOption, PluginTree } from "tisty-api";
import type { OpenPlugin } from "../api/pluginOpened";
import type { SheetWay } from "../api/pluginSheets";
import type { Papers } from "../core";
import { offered, openPlugins, useHosted } from "./host";
import { keepersOf, useSheetWays } from "./sheets";

export type FolderRoot = PluginTree["root"];

export interface FolderKept {
  readonly plugin: OpenPlugin;
  readonly tree: PluginTree;
}

/** The plugin that keeps a folder of Tisty's own, and what it declares of it. */
export const folderKept = (
  root: FolderRoot,
  plugins: readonly OpenPlugin[] = openPlugins(),
  ways?: readonly SheetWay[],
): FolderKept | null => {
  for (const plugin of keepersOf(`folder:${root}`, plugins, ways)) {
    const tree = offered(plugin).trees?.find((one) => one.root === root);
    if (tree) return { plugin, tree };
  }
  return null;
};

export function useFolderKept(root: FolderRoot): FolderKept | null {
  const { plugins } = useHosted();
  // Given rather than read inside: the compiler keeps an answer until something it was given changes.
  return folderKept(root, plugins, useSheetWays());
}

/** The same papers with new folders when what a plugin declares of one changes, which nothing in them says. */
export function usePapersKept(papers: Papers): Papers {
  const tree = useFolderKept("agents")?.tree;
  const { folders } = papers;
  const told = useMemo(
    () => (tree ? folders.map((one) => ({ ...one })) : folders),
    [folders, tree],
  );
  return useMemo(
    () => (told === papers.folders ? papers : { ...papers, folders: told }),
    [papers, told],
  );
}

export type FolderLook = Partial<PluginFolder>;

const PLAIN: FolderLook = {};

/** The name, the icon and the hue a plugin gives the folder it keeps; Tisty's own stand where it gives none. */
export const folderLook = (root: FolderRoot, kept = folderKept(root)): FolderLook =>
  kept?.tree.folder ?? PLAIN;

export const useFolderLook = (root: FolderRoot): FolderLook =>
  folderLook(root, useFolderKept(root));

const fallen = new Map<FolderRoot, string>();
const asked = new Map<FolderRoot, string>();
const listeners = new Set<() => void>();

const tell = () => {
  for (const one of listeners) one();
};

const listens = (changed: () => void) => {
  listeners.add(changed);
  return () => void listeners.delete(changed);
};

/** The page as that plugin brings it: updated or another's, it is another one. */
export const pageOf = ({ plugin }: FolderKept): string => `${plugin.id} ${plugin.print}`;

/** Tells that the page of a folder failed, or is there: what the menus left out comes back until it is. */
export const pageStands = (root: FolderRoot, page: string, stands: boolean): void => {
  if (stands) fallen.delete(root);
  else fallen.set(root, page);
};

const NOTHING: readonly PluginFolderOption[] = [];

/** What the menus of a folder leave out while its page stands. */
export const folderHides = (root: FolderRoot): readonly PluginFolderOption[] => {
  const kept = folderKept(root);
  if (!kept || fallen.get(root) === pageOf(kept)) return NOTHING;
  return kept.tree.hides ?? NOTHING;
};

/** What the plugin asked its page to open at, still to be told; `take` gives it once. */
export const openAsked = (root: FolderRoot): string | null => asked.get(root) ?? null;

export const useOpenAsked = (root: FolderRoot): string | null =>
  useSyncExternalStore(listens, () => openAsked(root));

export const takeOpen = (root: FolderRoot): string | null => {
  const open = openAsked(root);
  if (asked.delete(root)) tell();
  return open;
};

let opener: ((root: FolderRoot) => void) | null = null;

export const setPageOpener = (next: typeof opener): void => {
  opener = next;
};

/** Whether the plugin declares a page for a folder and, when it is asked to open at something, that too. */
export const declaresPage = (plugin: string, open?: string): boolean =>
  openPlugins()
    .find((one) => one.id === plugin)
    ?.contributes?.trees?.some(
      ({ page, opens = [] }) => page !== undefined && (open === undefined || opens.includes(open)),
    ) ?? false;

/** Opens the page of the folder that plugin keeps. Nothing opens while another shows it, and the plugin is not told. */
export const openPage = (plugin: string, open?: string): void => {
  const mine = openPlugins()
    .find((one) => one.id === plugin)
    ?.contributes?.trees?.find(({ page }) => page !== undefined);
  if (!opener || !mine || folderKept(mine.root)?.plugin.id !== plugin) return;
  if (open === undefined) asked.delete(mine.root);
  else asked.set(mine.root, open);
  opener(mine.root);
  tell();
};
