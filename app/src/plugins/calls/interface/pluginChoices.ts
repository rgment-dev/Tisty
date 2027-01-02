import type { BarPlace, CommandRunArgs, PluginBarItem } from "tisty-api";
import type { AgentsAt } from "../../../agentsSync";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { type BarsMet, pluginBarsMet, pluginSees, type Seen } from "../../../api/plugins";
import type { Choice } from "../../../ui/Menu";
import { countSaid, itemOf } from "../../kept/items";
import { lackingSince } from "../../kept/lacking";
import { barOf, commandsOf, offered } from "../../kept/offered";
import { openPlugins, runCommand } from "../../kept/opened";
import { rowOf } from "../../kept/rows";
import { notDone } from "../../kept/saying";
import { holderOf } from "../../kept/sheets";
import { soon } from "../../kept/soon";
import { wake } from "../../kept/waking";

type Context = Omit<CommandRunArgs, "command">;
type FailWith = (text: string) => void;

const PLAIN = "puzzle";

/** What could not be done is said once: a permission it lacks is already told, with the way to give it. */
export const commandSaid = (
  plugin: Pick<OpenPlugin, "id" | "name">,
  asked: CommandRunArgs,
  failWith: FailWith,
): void => {
  const lacked = lackingSince(plugin.id);
  void runCommand(plugin.id, asked).catch((problem) => {
    if (!lacked()) failWith(notDone(plugin.name, problem));
  });
};

const choice = (
  plugin: OpenPlugin,
  key: string,
  title: string,
  asked: CommandRunArgs,
  failWith: FailWith,
): Choice => ({
  key: `plugin:${plugin.id}:${key}`,
  glyph: PLAIN,
  label: title,
  hint: plugin.name,
  words: plugin.name,
  onPick: () => commandSaid(plugin, asked, failWith),
});

/** Whether only Rust can tell if it goes here: by what a document says, whose folder it is in or how its mirror stands. */
const looks = ({ when = {} }: PluginBarItem): boolean =>
  ["filter", "folder", "mirror"].some((one) => one in when);

const NONE_MET: BarsMet = {};

const holds = (
  item: PluginBarItem,
  plugin: string,
  seen: Seen,
  agents: AgentsAt | null,
  met: BarsMet,
): boolean => {
  if (!(plugin in seen.by)) return false;
  if (looks(item) && !met[plugin]?.includes(item.id)) return false;
  const { kinds, locked = seen.locked, archived = seen.archived } = item.when ?? {};
  const { agents: at = agents?.at, syncs = agents?.syncs } = item.when ?? {};
  if (at !== agents?.at || syncs !== agents?.syncs) return false;
  const kind = seen.by[plugin];
  return (
    locked === seen.locked &&
    archived === seen.archived &&
    (!kinds || (kind !== null && kinds.includes(kind)))
  );
};

export const barChoices = (
  where: BarPlace,
  seen: Seen,
  context: Context,
  failWith: FailWith,
  agents: AgentsAt | null = null,
  met = NONE_MET,
  folder = "",
): Choice[] =>
  barOf(openPlugins(), where)
    .filter(({ plugin, item }) => holds(item, plugin.id, seen, agents, met))
    .flatMap(({ plugin, item }): Choice[] => {
      const now = itemOf(plugin.id, "bar", item.id);
      if (now?.hidden || !item.command) return [];
      const reason = now?.disabled ? item.reason : undefined;
      const whose = item.when?.agents === "assistant" && agents?.at === "assistant" ? agents : null;
      const asked = { ...context, command: item.command, ...(whose && { agent: whose.id }) };
      const title =
        where === "folder" ? item.title.replace("{name}", () => whose?.name ?? folder) : item.title;
      const plain = choice(plugin, item.id, title, asked, failWith);
      return [
        {
          ...plain,
          glyph: item.icon ?? PLAIN,
          group: plugin.name,
          hint: reason,
          mark: countSaid(now?.count),
          on: now?.active || undefined,
          onPick: reason ? () => failWith(reason) : plain.onPick,
        },
      ];
    });

let latest = 0;

/** Whatever menu opens, the one still waiting for Rust does not open over it. Tells whether it is still the last. */
export const dropWaiting = (): (() => boolean) => {
  latest += 1;
  const mine = latest;
  return () => mine === latest;
};

/** Opens a menu with what plugins add to it at its end; with nothing to add, at once. `folder` is the name of the one it opens on, which goes in a title and to no plugin. */
export const withBars = (
  where: Exclude<BarPlace, "view" | "block">,
  id: string,
  context: Context,
  failWith: FailWith,
  open: (theirs: Choice[]) => void,
  agents: AgentsAt | null = null,
  folder?: string,
) => {
  latest += 1;
  const mine = latest;
  const theirs = barOf(openPlugins(), where);
  if (theirs.length === 0) return open([]);
  for (const { plugin } of theirs) wake(plugin.id);
  const looking = theirs.filter(({ item }) => looks(item)).map(({ plugin }) => plugin.id);
  const met =
    looking.length > 0
      ? soon(pluginBarsMet(where, id, [...new Set(looking)])).catch(() => NONE_MET)
      : NONE_MET;
  void Promise.all([soon(pluginSees(where, id)), met])
    .then(([seen, met]) => barChoices(where, seen, context, failWith, agents, met, folder))
    .catch((): Choice[] => [])
    .then((choices) => {
      if (mine === latest) open(choices);
    });
};

/** Has a menu opened with what plugins add to it, for whoever draws it without knowing what they are. */
export type AsksBars = (open: (theirs: Choice[]) => void) => void;

/** What a plugin adds to the menu of its own entry in the sidebar. */
export const viewChoices = (plugin: string, view: string, failWith: FailWith): Choice[] =>
  barChoices(
    "view",
    { locked: false, archived: false, by: { [plugin]: null } },
    { view },
    failWith,
  );

export const sheetChoices = (kind: string, failWith: FailWith): Choice[] => {
  const shows = holderOf(kind) ?? rowOf(kind)?.plugin.id;
  const plugin = openPlugins().find((one) => one.id === shows);
  if (!plugin) return [];
  const { commands, sheets = [] } = offered(plugin);
  const menu = sheets.find((one) => one.kind === kind)?.menu ?? [];
  return menu.flatMap((id) => {
    const command = commands.find((one) => one.id === id);
    return command ? [choice(plugin, id, command.title, { command: id }, failWith)] : [];
  });
};

export const commandChoices = (context: Context, failWith: FailWith): Choice[] =>
  commandsOf(openPlugins()).map(({ plugin, command, title }) =>
    choice(plugin, command, title, { ...context, command }, failWith),
  );
