import { agentsTree, folderShown, isAgentsFolder } from "./agentsSync";
import type { List } from "./api/tasks";
import type { Folded } from "./core";
import { AGENTS_HUE } from "./folders";
import type { GroupShown } from "./plugins/kept/linksSeen";

// What the brain paints its zones by: each folder as the window names it, then each list.
export const brainGroups = (folders: readonly Folded[], lists: readonly List[]): GroupShown[] => {
  const agents = agentsTree(folders);
  return [
    ...folders.map((one) => ({
      id: one.id,
      name: folderShown(one),
      color: (isAgentsFolder(one) ? AGENTS_HUE : one.color) ?? null,
      agents: agents.has(one.id),
    })),
    ...lists.map(({ id, name, color }) => ({ id, name, color: color ?? null, agents: false })),
  ];
};
