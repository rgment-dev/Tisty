import { useMemo, useSyncExternalStore } from "react";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { pluginSheetRows, type Rowed } from "../../../api/pluginSheets";
import { countSaid, type Items, itemOf, useItems } from "../../kept/items";
import { offered } from "../../kept/offered";
import { openPlugins, useHosted } from "../../kept/opened";

export interface TypeRow {
  readonly kind: string;
  readonly plugin: OpenPlugin;
  readonly title: string;
  readonly icon: string;
}

const NONE: readonly Rowed[] = [];
const FIRST = ["ideas", "diary"];

// Nobody knows who shows them until Rust answers once.
let held: readonly Rowed[] | null = null;
let asked = 0;
const listeners = new Set<() => void>();

export const setRows = (next: readonly Rowed[] | null) => {
  asked += 1;
  held = next;
  for (const one of listeners) one();
};

const rowed = (plugin: OpenPlugin, kind: string) =>
  offered(plugin).sheets?.find((one) => one.kind === kind)?.row;

const givesRows = (plugins: readonly OpenPlugin[]): boolean =>
  plugins.some((one) => offered(one).sheets?.some((sheet) => sheet.row));

/** Rust says who shows each type; only the last answer asked for counts. */
export async function readRows(plugins: readonly OpenPlugin[]): Promise<void> {
  asked += 1;
  const mine = asked;
  // With none to ask for it is not known either, so the next to arrive are waited for.
  if (!givesRows(plugins)) return setRows(null);
  const said = await pluginSheetRows().catch(() => NONE);
  if (mine === asked) setRows(Array.isArray(said) ? said : NONE);
}

const placeOf = ({ kind }: TypeRow): number => {
  const at = FIRST.indexOf(kind);
  return at < 0 ? FIRST.length : at;
};

export const rowsOf = (
  plugins: readonly OpenPlugin[],
  who: readonly Rowed[] = held ?? NONE,
  items?: Items,
): TypeRow[] =>
  who
    .flatMap(({ kind, plugin: id }): TypeRow[] => {
      const plugin = plugins.find((one) => one.id === id);
      const row = plugin && rowed(plugin, kind);
      // Taken out of sight by its plugin, its documents go back to where they were.
      return row && !itemOf(plugin.id, "row", kind, items)?.hidden
        ? [{ kind, plugin, title: row.title, icon: row.icon }]
        : [];
    })
    .sort((one, two) => placeOf(one) - placeOf(two) || one.title.localeCompare(two.title));

export const rowsNow = (): TypeRow[] => rowsOf(openPlugins());

export const rowOf = (kind: string): TypeRow | undefined =>
  rowsNow().find((one) => one.kind === kind);

/** `opening` until it is known who shows each type, so what a row gathers is not seen first out of its place. */
export const useRows = (): { rows: TypeRow[]; opening: boolean } => {
  const { plugins, loaded } = useHosted();
  const who = useSyncExternalStore(
    (changed) => {
      listeners.add(changed);
      return () => listeners.delete(changed);
    },
    () => held,
  );
  const items = useItems();
  return useMemo(
    () => ({
      rows: rowsOf(plugins, who ?? NONE, items),
      opening: !loaded || (who === null && givesRows(plugins)),
    }),
    [plugins, loaded, who, items],
  );
};

export const countOf = ({ kind, plugin }: TypeRow, items: Items): string | undefined =>
  countSaid(itemOf(plugin.id, "row", kind, items)?.count);

export const countLabelOf = ({ kind, plugin }: TypeRow, items: Items): string | undefined => {
  const now = itemOf(plugin.id, "row", kind, items);
  return now?.count ? now.countLabel : undefined;
};
