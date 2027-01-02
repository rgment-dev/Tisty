import { afterEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

const { call, doors } = vi.hoisted(() => ({
  call: vi.fn(),
  doors: {
    "places.list": { any: [], does: "reads" },
    "files.list": { any: ["files.attached", "files.read"], does: "reads" },
    "files.add": { any: ["files.add"], does: "writes" },
    "tasks.close": { any: ["tasks.close"], does: "writes" },
    "places.ask": { any: ["files.read"], does: "asks" },
    "nobody.asks": { any: ["nobody.asks"], does: "asks" },
  },
}));
vi.mock("../api/plugins", () => ({
  pluginCall: call,
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
vi.mock("../plugins/kept/api", async (real) => ({
  ...(await real<typeof import("../plugins/kept/api")>()),
  DOORS: doors,
}));
vi.mock("../plugins/calls/files/files", () => ({
  files: () => () => ({
    "places.ask": { permission: "files.read", patient: true, run: async () => "asked" },
    "files.read": { permission: "files.read", run: async () => "too soon" },
  }),
}));

import { openBridge } from "../plugins/door/bridge";
import { nextMethods } from "../plugins/door/families";
import { reads } from "../plugins/door/methods";
import { commanded, type Hand, handOf, oneGesture } from "../plugins/kept/gesture";
import { writes } from "../plugins/kept/methodPermissions";

const plugin = { id: "acme", name: "Acme", granted: [], hears: [] } as unknown as OpenPlugin;
const asked = (hand: Hand = handOf(() => true)) => nextMethods(plugin, hand, () => true);

const answerTo = (method: string, granted: readonly string[], hand?: Hand) => {
  const { port1, port2 } = new MessageChannel();
  const methods = { ...reads(plugin.id, hand), ...asked(hand) };
  const grants = new Map(granted.map((permission) => [permission, { permission }]));
  const bridge = openBridge(port1, { methods, grants });
  return new Promise<Record<string, unknown>>((done) => {
    port2.onmessage = ({ data }) => {
      bridge.stop();
      done(JSON.parse(data));
    };
    port2.postMessage(JSON.stringify({ jsonrpc: "2.0", id: 1, method, params: {} }));
  });
};

afterEach(() => call.mockReset());

describe("the calls of the next minor", () => {
  it("go to Rust as they come once Tisty answers them", async () => {
    call.mockResolvedValue({ items: [], next: null });
    await expect(answerTo("files.list", ["files.read"])).resolves.toMatchObject({
      result: { items: [], next: null },
    });
    expect(call).toHaveBeenCalledWith("acme", "files.list", {}, "token");
  });

  it("are refused to who holds none of what opens them, and open to all when nothing does", async () => {
    call.mockResolvedValue([]);
    await expect(answerTo("files.list", ["docs.read"])).resolves.toMatchObject({
      error: { message: "denied", data: { lacks: { permission: "files.attached" } } },
    });
    expect(call).not.toHaveBeenCalled();
    await expect(answerTo("places.list", [])).resolves.toMatchObject({ result: [] });
  });

  it("are not there while Tisty does not answer them, whatever their family says", async () => {
    const since = ["docs.create", "docs.append"];
    expect(Object.keys(asked()).filter((name) => !since.includes(name))).toEqual(["places.ask"]);
    await expect(answerTo("files.read", ["files.read"])).resolves.toMatchObject({
      error: { message: "unknown" },
    });
  });

  it("never reach Rust when they ask the person and no window of theirs does", async () => {
    await expect(answerTo("nobody.asks", ["nobody.asks"])).resolves.toMatchObject({
      error: { message: "unknown" },
    });
    expect(call).not.toHaveBeenCalled();
  });

  it("say that the person did it only once for each press, and only where it changes something", async () => {
    call.mockResolvedValue(null);
    const gesture = oneGesture();
    gesture.made();
    await answerTo("files.add", ["files.add"], gesture);
    expect((await gesture.claim())?.()).toBe(true);
    await answerTo("tasks.close", ["tasks.close"], gesture);
    await answerTo("tasks.close", ["tasks.close"], gesture);
    expect(call.mock.calls).toEqual([
      ["acme", "files.add", {}, "token"],
      ["acme", "tasks.close", {}, "token", { kind: "pressed" }],
      ["acme", "tasks.close", {}, "token"],
    ]);
  });

  it("give back what the person pressed only when Tisty was busy", async () => {
    const said = async (code: string) => {
      call.mockReset().mockRejectedValueOnce(code).mockResolvedValue(null);
      const gesture = oneGesture();
      gesture.made();
      await answerTo("tasks.close", ["tasks.close"], gesture);
      await answerTo("tasks.close", ["tasks.close"], gesture);
      return call.mock.calls.map((all) => all[4]?.kind);
    };
    expect(await said("busy")).toEqual(["pressed", "pressed"]);
    for (const code of ["changed", "missing", "unfit", "denied"])
      expect(await said(code)).toEqual(["pressed", undefined]);
  });

  it("never say that the person pressed for what a command of the plugin does as it runs", async () => {
    call.mockResolvedValue(null);
    const gesture = oneGesture();
    const running = commanded(() => true, gesture);
    await answerTo(
      "tasks.close",
      ["tasks.close"],
      handOf(() => true),
    );
    await answerTo("tasks.close", ["tasks.close"], running);
    gesture.made();
    await answerTo("tasks.close", ["tasks.close"], running);
    expect(call.mock.calls).toEqual([
      ["acme", "tasks.close", {}, "token"],
      ["acme", "tasks.close", {}, "token"],
      ["acme", "tasks.close", {}, "token", { kind: "pressed" }],
    ]);
  });

  it("wait for the person or for the write as each one does", () => {
    const methods = { ...reads(plugin.id), ...asked() };
    expect(methods["places.ask"].patient).toBe(true);
    expect(methods["files.add"].lasting).toBe(true);
    expect(writes("files.add")).toBe(true);
    expect([methods["files.list"].patient, methods["files.list"].lasting]).toEqual([
      undefined,
      undefined,
    ]);
  });
});
