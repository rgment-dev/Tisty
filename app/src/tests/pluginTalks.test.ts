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
vi.mock("../plugins/kept/api", async (real) => ({
  ...(await real<typeof import("../plugins/kept/api")>()),
  DOORS: {
    "talks.get": { any: ["talks.open"], does: "reads" },
    "files.read": { any: ["files.read"], does: "asks" },
    "talks.check": { any: ["talks.open"], does: "asks" },
    "talks.open": { any: ["talks.open"], does: "asks" },
  },
}));

import { t } from "../locales";
import { openBridge } from "../plugins/door/bridge";
import { nextMethods } from "../plugins/door/families";
import { reads } from "../plugins/door/methods";
import { handOf } from "../plugins/kept/gesture";
import { granted as grantsOf } from "../plugins/kept/grants";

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
});

it.each(["talks.get", "files.read"])(
  "%s answers however long the person takes about a password in it",
  async (name) => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const { port1, port2 } = new MessageChannel();
    const heard: { result?: unknown; error?: { message: string } }[] = [];
    const next = () =>
      new Promise<void>((done) => port2.addEventListener("message", () => done(), { once: true }));
    port2.onmessage = ({ data }) => heard.push(JSON.parse(data));
    const answers: ((said: unknown) => void)[] = [];
    called.mockImplementation(() => new Promise((done) => answers.push(done)));
    const granted = ["talks.open", "files.read", "secrets.pass"];
    const all = granted.map((permission) => ({ permission }));
    openBridge(port1, {
      methods: methods(false, granted),
      grants: grantsOf(all, all),
      onStopped: vi.fn(),
    });

    const params = { talk: "a", of: { place: "notes" }, form: "text" };
    port2.postMessage(JSON.stringify({ jsonrpc: "2.0", id: 1, method: name, params }));
    await vi.waitFor(() => expect(answers).toHaveLength(1));
    await vi.advanceTimersByTimeAsync(15_000);
    expect(heard).toEqual([]);
    const said = next();
    answers[0]?.({ items: [], content: { form: "text", text: "hello" } });
    await said;
    expect(heard[0]?.error).toBeUndefined();
    expect(heard[0]?.result).toBeTruthy();
    port1.close();
    port2.close();
    vi.useRealTimers();
    called.mockReset();
  },
);

it("starts no agent to look at it unless the person pressed something", async () => {
  await expect(methods(false)["talks.check"]?.run({})).rejects.toMatchObject({ message: "denied" });
  expect(called).not.toHaveBeenCalled();
});

it("asks the person for nothing by a call whose window is not there yet", () => {
  expect(methods(true)).not.toHaveProperty(["talks.open"]);
});
