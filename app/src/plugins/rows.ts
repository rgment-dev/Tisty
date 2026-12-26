import { useMemo, useSyncExternalStore } from "react";
import type { OpenPlugin } from "../api/pluginOpened";
import { pluginSheetRows, type Rowed } from "../api/pluginSheets";
import { offered, openPlugins, useHosted } from "./host";
import { itemOf } from "./items";

export interface TypeRow {
  readonly kind: string;
  readonly plugin: OpenPlugin;
  readonly title: string;
  readonly icon: string;
}

const NONE: readonly Rowed[] = [];
const FIRST = ["ideas", "diary"];

let held: readonly Rowed[] = NONE;
let asked = 0;
const listeners = new Set<() => void>();

export const setRows = (next: readonly Rowed[]) => {
  asked += 1;
  held = next;
  for (const one of listeners) one();
};

const rowed = (plugin: OpenPlugin, kind: string) =>
  offered(plugin).sheets?.find((one) => one.kind === kind)?.row;

/** Rust says who shows each type; only the last answer asked for counts. */
export async function readRows(plugins: readonly OpenPlugin[]): Promise<void> {
  asked += 1;
  const mine = asked;
  const any = plugins.some((one) => offered(one).sheets?.some((sheet) => sheet.row));
  const said = any ? await pluginSheetRows().catch(() => NONE) : NONE;
  if (mine === asked) setRows(Array.isArray(said) ? said : NONE);
}

const placeOf = ({ kind }: TypeRow): number => {
  const at = FIRST.indexOf(kind);
  return at < 0 ? FIRST.length : at;
};

export const rowsOf = (plugins: readonly OpenPlugin[], who: readonly Rowed[] = held): TypeRow[] =>
  who
    .flatMap(({ kind, plugin: id }): TypeRow[] => {
      const plugin = plugins.find((one) => one.id === id);
      const row = plugin && rowed(plugin, kind);
      return row ? [{ kind, plugin, title: row.title, icon: row.icon }] : [];
    })
    .sort((one, two) => placeOf(one) - placeOf(two) || one.title.localeCompare(two.title));

export const rowsNow = (): TypeRow[] => rowsOf(openPlugins());

export const rowOf = (kind: string): TypeRow | undefined =>
  rowsNow().find((one) => one.kind === kind);

export const useRows = (): TypeRow[] => {
  const { plugins } = useHosted();
  const who = useSyncExternalStore(
    (changed) => {
      listeners.add(changed);
      return () => listeners.delete(changed);
    },
    () => held,
  );
  return useMemo(() => rowsOf(plugins, who), [plugins, who]);
};

/** What its plugin says of the row now: its number, and whether it took it out of sight. */
export const rowNow = ({ kind, plugin }: TypeRow, all?: Parameters<typeof itemOf>[3]) =>
  itemOf(plugin.id, "row", kind, all);
