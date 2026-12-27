import type { PluginTree, TreeRow } from "tisty-api";
import type { OpenPlugin } from "../api/pluginOpened";

export const keeperPlugin = (tree: Partial<PluginTree> = {}): OpenPlugin => ({
  id: "agents",
  name: "Agents",
  provenance: "reviewedToChangeTisty",
  granted: ["ui.trees", "ui.commands"],
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [],
    trees: [{ id: "agents", root: "agents", ...tree }],
  },
});

export const standingOf = (rows: readonly TreeRow[]) => [
  { plugin: "agents", tree: "agents", root: "agents", rows, unsure: [] },
];
