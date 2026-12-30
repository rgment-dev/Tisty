import type { PluginTree } from "tisty-api";

/** The folders a tree or a card may be of: the one of the agents, or each of those the person gives the plugin. */
export type Stands = PluginTree["root"] | "chosen";

export const AGENTS_AT = "agents";
export const CHOSEN = "chosen";

/** One folder a plugin shows: that of the agents by its name, whatever its id, and any other by its id. */
export type FolderPlace = string;

export const standsOf = (place: FolderPlace): Stands => (place === AGENTS_AT ? AGENTS_AT : CHOSEN);

export const isOf = (one: { readonly root: Stands }, root: Stands): boolean => one.root === root;
