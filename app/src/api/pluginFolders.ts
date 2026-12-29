import { invoke } from "@tauri-apps/api/core";

export interface Named {
  readonly id: string;
  readonly name: string;
}

export interface Shower extends Named {
  /** Installed and turned off, it shows nothing until it is on again. */
  readonly asleep: boolean;
}

export interface FolderWay {
  readonly folder: string;
  /** With the folders above it, since two may share a name. */
  readonly name: string;
  /** Whether the person said it of this very folder, rather than of one above it. */
  readonly own: boolean;
  readonly by?: Shower;
  /** Whether who shows it may read it: only then is it told which folder it is. */
  readonly told?: boolean;
  readonly above?: { readonly name: string; readonly by: Shower };
}

export interface FolderWays {
  readonly offered: readonly Named[];
  readonly chosen: readonly FolderWay[];
  readonly free: readonly Named[];
}

export interface FolderHere {
  readonly offered: readonly Named[];
  readonly way: FolderWay;
}

export const pluginFolders = (): Promise<FolderWays | null> => invoke("plugin_folders");

export const pluginFolder = (folder: string): Promise<FolderHere> =>
  invoke("plugin_folder", { folder });

export const pluginFolderChoose = (folder: string, plugin: string | null): Promise<void> =>
  invoke("plugin_folder_choose", { folder, plugin });

export const pluginFolderFollow = (folder: string): Promise<void> =>
  invoke("plugin_folder_follow", { folder });
