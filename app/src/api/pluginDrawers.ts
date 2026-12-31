import { invoke } from "@tauri-apps/api/core";

/** A language that is nobody's, such as `csv`, and the open plugins that offer to draw its blocks. */
export interface DrawerWay {
  readonly language: string;
  /** Who draws it, or null while the person said nobody. */
  readonly plugin: string | null;
  readonly offered: readonly string[];
}

export const pluginDrawers = (): Promise<readonly DrawerWay[]> => invoke("plugin_drawers");

export const pluginDrawerChoose = (language: string, plugin: string | null): Promise<void> =>
  invoke("plugin_drawer_choose", { language, plugin });
