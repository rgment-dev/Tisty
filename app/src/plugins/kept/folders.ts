import { useMemo, useSyncExternalStore } from "react";
import type { PluginFolder, PluginFolderOption, PluginTree } from "tisty-api";
import type { FolderWay } from "../../api/pluginFolders";
import type { OpenPlugin } from "../../api/pluginOpened";
import type { SheetWay } from "../../api/pluginSheets";
import type { Papers } from "../../core";
import { folderWays, useFolderWays } from "../folderWays";
import { keepersOf, useSheetWays } from "../sheets";
import { offered } from "./offered";
import { openPlugins, useHosted } from "./opened";
import { AGENTS_AT, type FolderPlace, isOf, standsOf } from "./stands";

export type { FolderPlace };

export interface FolderKept {
  readonly plugin: OpenPlugin;
  readonly tree: PluginTree;
}

const givenTo = (place: FolderPlace, given: readonly FolderWay[]): FolderWay | undefined =>
  given.find((one) => one.folder === place && one.by && !one.by.asleep);

/** The plugin that shows a folder with rows or a page, and what it declares of it. */
export const folderKept = (
  place: FolderPlace,
  plugins: readonly OpenPlugin[] = openPlugins(),
  ways?: readonly SheetWay[],
  given: readonly FolderWay[] = folderWays().chosen,
): FolderKept | null => {
  const showing =
    place === AGENTS_AT
      ? keepersOf(`folder:${place}`, plugins, ways)
      : plugins.filter(({ id }) => givenTo(place, given)?.by?.id === id);
  for (const plugin of showing) {
    const tree = offered(plugin).trees?.find((one) => isOf(one, standsOf(place)));
    if (tree) return { plugin, tree };
  }
  return null;
};

/** The id of a folder as the page of whoever shows it is told it: nothing of one it may not read. */
export const toldAs = (
  place: FolderPlace,
  folder: string | null,
  given = folderWays().chosen,
): string | null => (place === AGENTS_AT || givenTo(place, given)?.told ? folder : null);

export function useFolderKept(root: FolderPlace): FolderKept | null {
  const { plugins } = useHosted();
  // Given rather than read inside: the compiler keeps an answer until something it was given changes.
  return folderKept(root, plugins, useSheetWays(), useFolderWays().chosen);
}

/** The folder of the person's that opens with the page of a plugin. One put away is held back from it, so it opens as any other. */
export function useGivenPage(folder?: {
  readonly id: string;
  readonly away: boolean;
}): string | null {
  const place = folder && !folder.away ? folder.id : "";
  return useFolderKept(place)?.tree.page === undefined ? null : place;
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
export const folderLook = (root: FolderPlace, kept = folderKept(root)): FolderLook =>
  kept?.tree.folder ?? PLAIN;

export const useFolderLook = (root: FolderPlace): FolderLook =>
  folderLook(root, useFolderKept(root));

const fallen = new Map<FolderPlace, string>();
const asked = new Map<FolderPlace, string>();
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
export const pageStands = (root: FolderPlace, page: string, stands: boolean): void => {
  if (stands) fallen.delete(root);
  else fallen.set(root, page);
};

const NOTHING: readonly PluginFolderOption[] = [];

/** What the menus of a folder leave out while its page stands. */
export const folderHides = (root: FolderPlace): readonly PluginFolderOption[] => {
  const kept = folderKept(root);
  if (!kept || fallen.get(root) === pageOf(kept)) return NOTHING;
  return kept.tree.hides ?? NOTHING;
};

/** What the plugin asked its page to open at, still to be told; `take` gives it once. */
export const openAsked = (root: FolderPlace): string | null => asked.get(root) ?? null;

export const useOpenAsked = (root: FolderPlace): string | null =>
  useSyncExternalStore(listens, () => openAsked(root));

export const takeOpen = (root: FolderPlace): string | null => {
  const open = openAsked(root);
  if (asked.delete(root)) tell();
  return open;
};

let opener: ((root: FolderPlace) => void) | null = null;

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

/** Opens the page of the folder that plugin shows, and of several, the first that opens at that. Nothing opens while another shows it, and the plugin is not told. */
export const openPage = (plugin: string, open?: string): void => {
  const places = [AGENTS_AT, ...folderWays().chosen.map((one) => one.folder)];
  const place = places.find((one) => {
    const kept = folderKept(one);
    return (
      kept?.plugin.id === plugin &&
      kept.tree.page !== undefined &&
      (open === undefined || kept.tree.opens?.includes(open))
    );
  });
  if (!opener || place === undefined) return;
  if (open === undefined) asked.delete(place);
  else asked.set(place, open);
  opener(place);
  tell();
};
