import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import * as template from "../../../npm/create-plugin/template/sdk/simulated.mjs";
import type { OpenPlugin } from "../api/pluginOpened";
import { writesAgents, writesHooks } from "../plugins/asking/agentsProposing";
import { settlesChanges } from "../plugins/asking/changesAsking";
import { settlesDrafts } from "../plugins/asking/draftsAsking";
import { deletesEntries } from "../plugins/asking/entryDeleting";
import { asksTargets } from "../plugins/asking/linkedAsking";
import { proposes } from "../plugins/asking/linkedProposing";
import { runs, TRY_METHOD } from "../plugins/asking/processAsking";
import { importsAgents } from "../plugins/calls/agents/agentsImporting";
import { marksHooks } from "../plugins/calls/agents/agentsMarking";
import { syncsAgents } from "../plugins/calls/agents/agentsSyncing";
import { rounds } from "../plugins/calls/syncing/rounds";
import { reads } from "../plugins/door/methods";
import type { Hand } from "../plugins/kept/gesture";
import { checks } from "../plugins/kept/linkedCheck";
import type { Methods } from "../plugins/kept/method";
import { DOORS } from "../plugins/kept/served";
import { notices } from "../plugins/noticing";
import { pageMethods } from "../plugins/pageMethods";
import { copies, leaves, opens } from "../plugins/running/opening";
import { readsToDraw } from "../plugins/running/pictures";
import { saves } from "../plugins/saving";

const { PAGES } = template as unknown as { PAGES: Record<string, readonly string[]> };

const plugin = { id: "demo", granted: [], off: [] } as unknown as OpenPlugin;
const hand = {} as Hand;
const GIVEN: Record<string, Methods> = {
  asksTargets: asksTargets(plugin, hand),
  checks: checks(plugin),
  copies: copies(plugin.id, () => true, hand),
  deletesEntries: deletesEntries(plugin, { kind: "diary" }, hand),
  importsAgents: importsAgents(plugin, hand),
  leaves: leaves(undefined, () => true),
  notices: notices(plugin.id),
  opens: opens(plugin.id, () => true, hand),
  pageMethods: pageMethods(plugin, () => true, hand),
  proposes: proposes(plugin, hand),
  settlesChanges: settlesChanges(plugin, hand),
  rounds: rounds(plugin.id, () => true),
  runs: runs(plugin, hand),
  saves: saves(
    plugin,
    () => true,
    hand,
    () => "",
  ),
  settlesDrafts: settlesDrafts(plugin, hand),
  marksHooks: marksHooks(plugin, hand),
  syncsAgents: syncsAgents(plugin, hand),
  writesAgents: writesAgents(plugin, hand),
  writesHooks: writesHooks(plugin, hand),
};
const FILES: Record<string, string> = {
  main: "PluginHost.tsx",
  view: "running/PluginStage.tsx",
  block: "running/blocks.ts",
  "block-window": "BlockWindow.tsx",
  "block-picture": "running/pictures.ts",
  sheet: "running/PluginSheet.tsx",
  card: "PluginCard.tsx",
  folder: "running/PluginFolder.tsx",
};

const read = (name: string) => readFileSync(resolve(process.cwd(), "src/plugins", name), "utf8");
const constants = new Map(
  [
    "running/blocks.ts",
    "running/sheetHold.ts",
    "sheets.ts",
    "calls/interface/cards.ts",
    ...Object.values(FILES),
  ].flatMap((name) =>
    [...read(name).matchAll(/const ([A-Z_]+) = "((?:block|sheet|card)\.[a-zA-Z]+)"/g)].map(
      ([, constant, said]) => [constant, said] as const,
    ),
  ),
);

const givenBy = (code: string): string[] => {
  const built = Object.entries(GIVEN).flatMap(([name, methods]) => {
    if (code.includes(`${name}(owner, asking)[TRY_METHOD]`)) return [TRY_METHOD];
    return new RegExp(`\\b${name}\\(`).test(code) ? Object.keys(methods) : [];
  });
  const own = [...code.matchAll(/(?:methods)?\[([A-Z_]+)\](?:: \{| = \{)/g)].flatMap(
    ([, name]) => constants.get(name) ?? [],
  );
  return [...built, ...own];
};

describe("the pages of the simulated Tisty", () => {
  const everywhere = Object.keys(reads(plugin.id));
  // The kit simulates the minor that is out, and knows nothing of what the next one adds.
  const later = (method: string) => method in DOORS;
  const real = new Map<string, Set<string>>();
  const drawing = Object.keys(readsToDraw(plugin.id));
  const rest = Object.keys(FILES).filter((page) => page !== "block-picture");
  for (const method of everywhere)
    if (!drawing.includes(method) && !later(method)) real.set(method, new Set(rest));
  for (const [page, file] of Object.entries(FILES))
    for (const method of givenBy(read(file)))
      if (!everywhere.includes(method) && !later(method))
        real.set(method, (real.get(method) ?? new Set<string>()).add(page));

  it("have each call that Tisty gives only to some, and no other", () => {
    const sorted = (pages: Iterable<string>) => [...pages].sort();
    expect(
      Object.fromEntries(Object.entries(PAGES).map(([name, all]) => [name, sorted(all)])),
    ).toEqual(Object.fromEntries([...real].map(([name, all]) => [name, sorted(all)])));
  });
});
