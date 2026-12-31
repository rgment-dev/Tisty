import type { OpenPlugin } from "../../api/pluginOpened";

// So many noes in a row say it all: past them the plugin asks for nothing more until Tisty opens again.
export const NOES_IN_A_ROW = 3;

// The very change or script the person said no to is not asked for again; one that differs may be.
const declined = new Map<string, Set<string>>();
const inARow = new Map<string, number>();

export const forgetNoes = () => {
  declined.clear();
  inARow.clear();
};

/** A button Tisty draws has to answer each time, so pressing one starts over what the plugin may ask. */
export const pressedAnew = (id: string) => {
  declined.delete(id);
  inARow.delete(id);
};

export const saidEnough = ({ id }: OpenPlugin) => (inARow.get(id) ?? 0) >= NOES_IN_A_ROW;
export const saidNoTo = ({ id }: OpenPlugin, print: string) =>
  declined.get(id)?.has(print) ?? false;
export const saidYes = ({ id }: OpenPlugin) => void inARow.delete(id);

export const turnedDown = ({ id }: OpenPlugin, print: string) =>
  void declined.set(id, new Set(declined.get(id)).add(print));

// `again` when the person did want it, and it could not be done: the same may then be asked for once more.
export function saidNo(plugin: OpenPlugin, print: string | readonly string[], again = false) {
  if (!again) for (const one of [print].flat()) turnedDown(plugin, one);
  inARow.set(plugin.id, (inARow.get(plugin.id) ?? 0) + 1);
}
