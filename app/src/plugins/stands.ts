import type { PluginTree } from "tisty-api";

/**
 * The folders a tree or a card may be of: the one of the agents, or each of those the person gives the plugin. A card may
 * also be of the documents of a type, wherever they are.
 */
export type Stands = PluginTree["root"] | "chosen" | "type";

export const AGENTS_AT = "agents";
export const CHOSEN = "chosen";
export const OF_TYPE = "type";

/** One folder a plugin shows: that of the agents by its name, whatever its id, and any other by its id. */
export type FolderPlace = string;

export const standsOf = (place: FolderPlace): Stands => (place === AGENTS_AT ? AGENTS_AT : CHOSEN);

export const isOf = (one: { readonly root: Stands }, root: Stands): boolean => one.root === root;
