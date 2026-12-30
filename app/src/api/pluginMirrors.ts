import { invoke } from "@tauri-apps/api/core";

/** Why no folder that a plugin keeps up to date moves on this computer. */
export type MirrorsStuck = "unread" | "newer" | "before";

export const pluginMirrorsStuck = (): Promise<MirrorsStuck | null> =>
  invoke("plugin_mirrors_stuck");
