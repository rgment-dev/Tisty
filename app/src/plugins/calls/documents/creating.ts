import type { Viewed } from "../../../api/app";
import type { PluginCreate } from "../../../api/pluginOpened";
import { pluginBlock, pluginStart } from "../../../api/plugins";
import { locale } from "../../../locales";
import { blocksOf, createsOf, isDiagram, type Shown } from "../../kept/offered";
import { openPlugins } from "../../kept/opened";

const ASKS = "create:";

export type Creating = Shown<PluginCreate>;
/** One that writes a block, so it may go inside a document there already. */
export type CreatingBlock = Shown<PluginCreate & { readonly language: string }>;
export type CreateAsked = `create:${string}`;

export const askedAs = ({ plugin, item }: Creating): CreateAsked =>
  `${ASKS}${plugin.id}/${item.id}`;

const writesBlock = (one: Creating): one is CreatingBlock => one.item.language !== undefined;

export const createAsked = (kind: string): CreatingBlock | undefined => {
  const all = createsOf(openPlugins()).filter(writesBlock);
  if (kind === "diagram" || kind === "diagramFrom") return all.find(isDiagram);
  return all.find((one) => askedAs(one) === kind);
};

export const startedAs = ({ plugin, item }: Creating, start: string) =>
  pluginStart(plugin.id, item.id, start, locale().split("-")[0]);

export const openedIn = async (
  { plugin, item }: Creating,
  paper: Viewed,
  at: number,
  nth: number,
  source: string,
): Promise<void> => {
  const block = blocksOf([plugin]).find((one) => one.item.language === item.language);
  if (!item.language || !block?.item.window) return;
  await pluginBlock({
    kind: "open",
    paper,
    at,
    nth,
    source,
    plugin: plugin.id,
    language: item.language,
  });
};
