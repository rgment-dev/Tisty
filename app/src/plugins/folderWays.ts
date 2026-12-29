import { useSyncExternalStore } from "react";
import {
  type FolderHere,
  type FolderWays,
  pluginFolder,
  pluginFolderChoose,
  pluginFolderFollow,
  pluginFolders,
} from "../api/pluginFolders";

const NONE: FolderWays = { offered: [], chosen: [], free: [] };
let ways: FolderWays = NONE;
let asked = 0;
const listeners = new Set<() => void>();

const now = () => ways;

const heard = (changed: () => void) => {
  listeners.add(changed);
  return () => listeners.delete(changed);
};

export const useFolderWays = (): FolderWays => useSyncExternalStore(heard, now, now);

/** Whether there is anything to say of who shows a folder: somebody who can, or a choice already made. */
export const anyFolderWay = (): boolean => ways.offered.length > 0 || ways.chosen.length > 0;

export async function seeFolderWays(): Promise<void> {
  asked += 1;
  const mine = asked;
  const next = await pluginFolders();
  if (mine !== asked) return;
  ways = next ?? NONE;
  for (const one of listeners) one();
}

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
