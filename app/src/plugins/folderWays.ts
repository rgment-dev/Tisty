import { useSyncExternalStore } from "react";
import {
  type FolderHere,
  type FolderWays,
  pluginFolder,
  pluginFolderChoose,
  pluginFolderFollow,
  pluginFolders,
} from "../api/pluginFolders";
import { readTrees } from "./calls/interface/trees";

const NONE: FolderWays = { offered: [], chosen: [], free: [] };
let ways: FolderWays = NONE;
let asked = 0;
let known = false;
const listeners = new Set<() => void>();

export const folderWays = () => ways;

const heard = (changed: () => void) => {
  listeners.add(changed);
  return () => listeners.delete(changed);
};

export const useFolderWays = (): FolderWays => useSyncExternalStore(heard, folderWays, folderWays);

/** Whether there is anything to say of who shows a folder: somebody who can, or a choice already made. */
export const anyFolderWay = (): boolean => ways.offered.length > 0 || ways.chosen.length > 0;

export async function seeFolderWays(): Promise<void> {
  asked += 1;
  const mine = asked;
  const next = await pluginFolders();
  if (mine !== asked) return;
  const was = ways;
  const first = !known;
  ways = next ?? NONE;
  known = true;
  for (const one of listeners) one();
  const moved = given(was, ways);
  // As Tisty opens nothing moved: each page asks for its folders when it starts.
  if (first || moved.size === 0) return;
  await readTrees();
  for (const plugin of moved) teller?.(plugin);
}

const showing = ({ chosen }: FolderWays) =>
  new Map(chosen.flatMap(({ folder, by, told }) => (by ? [[folder, { by, told }]] : [])));

/** The plugins one of whose folders was given to them or taken from them. */
const given = (was: FolderWays, next: FolderWays): ReadonlySet<string> => {
  const [before, after] = [showing(was), showing(next)];
  const moved = new Set<string>();
  for (const folder of new Set([...before.keys(), ...after.keys()])) {
    const [one, other] = [before.get(folder), after.get(folder)];
    if (one?.by.id === other?.by.id && one?.told === other?.told) continue;
    for (const by of [one?.by, other?.by]) if (by) moved.add(by.id);
  }
  return moved;
};

let teller: ((plugin: string) => void) | null = null;

/** Says who tells a plugin that the folders it shows are others. */
export const setFoldersTeller = (next: typeof teller): void => {
  teller = next;
};

/** A folder goes as the one above it, as Tisty shows any, or as a plugin shows it. */
export type Pick = { readonly follow: true } | { readonly plugin: string | null };

export const pickFolder = (folder: string, pick: Pick): Promise<void> =>
  ("follow" in pick ? pluginFolderFollow(folder) : pluginFolderChoose(folder, pick.plugin)).then(
    seeFolderWays,
  );

let opening = 0;

/** What the menu of a folder offers, asked as it opens, and nothing where no plugin shows folders. */
export const withFolderHere = (folder: string, then: (here: FolderHere | null) => void): void => {
  opening += 1;
  const mine = opening;
  if (ways.offered.length === 0) return void then(null);
  // Another menu asked for meanwhile is the one that opens.
  void pluginFolder(folder)
    .catch(() => null)
    .then((here) => {
      if (mine === opening) then(here);
    });
};
