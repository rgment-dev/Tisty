import { useSyncExternalStore } from "react";
import type { PluginAround, PluginDocOption } from "tisty-api";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { type Mounted, pluginSheet, type SheetWay } from "../../../api/pluginSheets";
import { offered } from "../../kept/offered";
import { openPlugins } from "../../kept/opened";
import { FOLDER, keepersOf, seenPlain } from "../../kept/sheets";
import { soon } from "../../kept/soon";
import { AGENTS_AT, isOf } from "../../kept/stands";

/** What stands around a document while a plugin draws it: what the manifest leaves out stays as Tisty has it. */
export interface Around {
  readonly panel: boolean;
  readonly hides: readonly PluginDocOption[];
}

const NOTHING: readonly PluginDocOption[] = [];

const told = (one: PluginAround | undefined): Around => ({
  panel: one?.panel === "shown",
  hides: one?.hides ?? NOTHING,
});

export const aroundSheet = (
  { plugin, kind }: Pick<Mounted, "plugin" | "kind">,
  plugins: readonly OpenPlugin[] = openPlugins(),
): Around => {
  const owner = plugins.find((one) => one.id === plugin);
  return told(owner && offered(owner).sheets?.find((one) => one.kind === kind));
};

/** Around the documents of the agents, for whoever shows their folder; nothing when nobody does. */
export const aroundCard = (
  plugins: readonly OpenPlugin[] = openPlugins(),
  ways?: readonly SheetWay[],
): Around | null => {
  const card = keepersOf(FOLDER, plugins, ways)
    .flatMap((one) => offered(one).cards ?? [])
    .find((one) => isOf(one, AGENTS_AT));
  return card ? told(card) : null;
};

const fallen = new Set<string>();
const listeners = new Set<() => void>();

const tell = () => {
  for (const one of listeners) one();
};

/** Keeps told that the card of a document failed, so what stood around it comes back; the answer takes it back. */
export const cardFell = (file: string): (() => void) => {
  fallen.add(file);
  tell();
  return () => {
    fallen.delete(file);
    tell();
  };
};

export const useCardFell = (file: string | undefined): boolean =>
  useSyncExternalStore(
    (changed) => {
      listeners.add(changed);
      return () => listeners.delete(changed);
    },
    () => file !== undefined && fallen.has(file),
  );

const anyHides = (plugins: readonly OpenPlugin[]): boolean =>
  plugins.some((one) => offered(one).sheets?.some((sheet) => sheet.hides?.length));

/** What the menu of a document leaves out, known at once unless Rust has to say who draws it. */
export const hiddenIn = (
  file: string,
  ofAgents: boolean,
): readonly PluginDocOption[] | Promise<readonly PluginDocOption[]> => {
  if (ofAgents)
    return fallen.has(file) || seenPlain(file) ? NOTHING : (aroundCard()?.hides ?? NOTHING);
  if (seenPlain(file) || !anyHides(openPlugins())) return NOTHING;
  return soon(pluginSheet(file)).then(
    (mounted) => (mounted ? aroundSheet(mounted).hides : NOTHING),
    () => NOTHING,
  );
};
