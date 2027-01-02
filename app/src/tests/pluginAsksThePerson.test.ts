import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import { isWrite } from "../../../npm/create-plugin/template/sdk/line";
import { patienceFor } from "../../../npm/create-plugin/template/sdk/patience";
import type { OpenPlugin } from "../api/pluginOpened";
import { writesAgents, writesHooks } from "../plugins/asking/agentsProposing";
import { settlesChanges } from "../plugins/asking/changesAsking";
import { settlesDrafts } from "../plugins/asking/draftsAsking";
import { deletesEntries } from "../plugins/asking/entryDeleting";
import { asksTargets } from "../plugins/asking/linkedAsking";
import { proposes } from "../plugins/asking/linkedProposing";
import { runs } from "../plugins/asking/processAsking";
import { importsAgents } from "../plugins/calls/agents/agentsImporting";
import { marksHooks } from "../plugins/calls/agents/agentsMarking";
import { syncsAgents } from "../plugins/calls/agents/agentsSyncing";
import { asksPermissions } from "../plugins/door/permissions";
import type { Wiring } from "../plugins/kept/bridge";
import { handOf } from "../plugins/kept/gesture";
import type { Methods } from "../plugins/kept/method";
import { saves } from "../plugins/kept/saving";
import { above } from "./above";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));

const CONTRACT = JSON.parse(
  readFileSync(above("packages/tisty-api/contract/openrpc.json"), "utf8"),
) as { methods: { name: string; "x-tisty-since": string; "x-tisty-asks-the-person"?: boolean }[] };

// Those of 1.1 are given by the window apart, and network.fetch asks only from then on.
const FIRST = CONTRACT.methods.filter(
  (one) => one["x-tisty-since"] === "1.0" && one.name !== "network.fetch",
);

const plugin = { id: "acme", name: "Acme", granted: [], hears: [] } as unknown as OpenPlugin;
const hand = handOf(() => true);

const tables: Methods[] = [
  asksTargets(plugin, hand),
  proposes(plugin, hand),
  settlesDrafts(plugin, hand),
  settlesChanges(plugin, hand),
  asksPermissions(plugin.id, { methods: {} } as unknown as Wiring),
  runs(plugin, hand),
  saves(
    plugin,
    () => true,
    hand,
    () => "name",
  ),
  writesAgents(plugin, hand),
  writesHooks(plugin, hand),
  importsAgents(plugin, hand),
  syncsAgents(plugin, hand),
  marksHooks(plugin, hand),
  deletesEntries(plugin, { kind: "diary" }, hand),
];

const patient = tables
  .flatMap((table) => Object.entries(table))
  .filter(([, method]) => method.patient)
  .map(([name]) => name)
  .sort();

describe("the methods that ask the person", () => {
  it("are the ones a plugin never gives up on, beside the ones that write", () => {
    const lasting = FIRST.map(({ name }) => name).filter(
      (name) => patienceFor(name) === null && !isWrite(name),
    );
    expect(lasting.sort()).toEqual(patient);
  });

  it.each(["agents.runSync", "agents.setSync"])(
    "%s waits as long as the files of the agents take",
    (name) => {
      expect(patient).toContain(name);
      expect(patienceFor(name)).toBeNull();
    },
  );

  it("are the ones the contract marks, among those it declares", () => {
    const declared = FIRST.filter((one) => patient.includes(one.name));
    const marked = FIRST.filter((one) => one["x-tisty-asks-the-person"] === true);
    expect(marked.length).toBeGreaterThan(0);
    expect(declared.map((one) => one.name)).toEqual(marked.map((one) => one.name));
  });
});
