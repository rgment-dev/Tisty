import { expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

const { called } = vi.hoisted(() => ({ called: vi.fn() }));
vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  PLUGIN_TALKS: true,
}));
vi.mock("../api/plugins", () => ({
  pluginCall: called,
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
vi.mock("../plugins/served", async (real) => ({
  ...(await real<typeof import("../plugins/served")>()),
  DOORS: {
    "talks.get": { any: ["talks.open"], does: "reads" },
    "talks.check": { any: ["talks.open"], does: "asks" },
    "talks.open": { any: ["talks.open"], does: "asks" },
  },
}));

import { t } from "../locales";
import { handOf } from "../plugins/gesture";
import { reads } from "../plugins/methods";
import { nextMethods } from "../plugins/next";

const plugin = { id: "acme", name: "Acme", granted: [] } as unknown as OpenPlugin;
// As the host puts them together, so what goes straight to Rust would show if it won.
const methods = (pressed: boolean, granted: string[] = []) => ({
  ...reads(plugin.id),
  ...nextMethods(
    { ...plugin, granted },
    handOf(() => pressed),
    () => true,
  ),
});

it("says what Tisty tells of a conversation in the person's language, and leaves the rest as it came", async () => {
  const said = { kind: "said", id: "1", text: "hello" };
  const word = { kind: "notice", id: "2", text: "", word: "stopped" };
  const own = { kind: "notice", id: "3", text: "in the agent's words" };
  called.mockResolvedValueOnce({ talk: "a", items: [said, word, own], next: "4" });

  const told = await methods(false)["talks.get"]?.run({ talk: "a" });

  const notice = { kind: "notice", id: "2", text: t("pluginTalkStopped") };
  expect(told).toEqual({ talk: "a", items: [said, notice, own], next: "4" });
  // The person may be asked about a password in it by the page that reads it.
  expect(called.mock.lastCall?.[5]).toBeTruthy();
  expect(methods(false)["talks.get"]).toMatchObject({ waits: true, within: undefined });
  const asked = methods(false, ["secrets.pass"])["talks.get"];
  expect(asked?.within).toBeGreaterThan(3_600_000);
});

it("starts no agent to look at it unless the person pressed something", async () => {
  await expect(methods(false)["talks.check"]?.run({})).rejects.toMatchObject({ message: "denied" });
  expect(called).not.toHaveBeenCalled();
});

it("asks the person for nothing by a call whose window is not there yet", () => {
  expect(methods(true)).not.toHaveProperty(["talks.open"]);
});
