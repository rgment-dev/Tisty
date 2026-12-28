const lent = new Set<string>();

/** Notes that this plugin was given the page of a player to put in its own. */
export const lendsPlayer = (plugin: string): void => {
  lent.add(plugin);
};

/** Forgets a plugin with no frame left in this window. */
export const closesPlayers = (plugin: string): void => {
  lent.delete(plugin);
};

/** Whether a frame inside that plugin's can be a player. Where none is lent, whatever speaks from there is the plugin's. */
export const hasPlayer = (plugin: string): boolean => lent.has(plugin);
