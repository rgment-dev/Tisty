import type { OpenPlugin } from "../../api/pluginOpened";

export interface Grant {
  permission: string;
  within?: readonly string[];
}

export type Grants = ReadonlyMap<string, Grant>;

function narrowed(declared?: readonly string[], approved?: readonly string[]) {
  if (!declared) return approved;
  if (!approved) return declared;
  return declared.filter((one) => approved.includes(one));
}

export function granted(declared: readonly Grant[], approved: readonly Grant[]): Grants {
  const kept = new Map<string, Grant>();
  for (const asked of declared) {
    const yes = approved.find((one) => one.permission === asked.permission);
    if (!yes) continue;
    const within = narrowed(asked.within, yes.within);
    kept.set(
      asked.permission,
      within ? { permission: asked.permission, within } : { permission: asked.permission },
    );
  }
  return kept;
}

export const grantsOf = (plugin: OpenPlugin): Grants =>
  new Map(plugin.granted.map((permission) => [permission, { permission }]));
