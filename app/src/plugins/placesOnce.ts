import { pluginPlacedPageGone } from "../api/pluginPlaces";

const some = new Set<string>();

/** The person chose something for this plugin for one time alone. */
export const choseOnce = (plugin: string) => void some.add(plugin);

/** Its page is gone, and what was for one time goes with it. */
export function pageGone(plugin: string): void {
  if (some.delete(plugin)) void pluginPlacedPageGone(plugin).catch(() => undefined);
}
