import { act, cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

const calls = vi.hoisted(() => new Map<string, ReturnType<typeof vi.fn>>());
const page = vi.hoisted(() => ({ heard: true, stopped: false }));
const made = vi.hoisted(() => [] as string[]);
const heard = vi.hoisted(() => ({
  told: {} as Record<string, (event: { payload: unknown }) => void>,
}));

vi.mock("../api/pluginShapes", () => ({ pluginShaped: vi.fn(async () => undefined) }));
vi.mock("../api/plugins", () => ({
  pluginItems: () => Promise.resolve([]),
  pluginItemsForget: () => Promise.resolve(),
  pluginRuns: vi.fn(async () => []),
  pluginCall: vi.fn().mockResolvedValue({}),
  pluginsOpen: vi.fn(async () => []),
  pluginWorked: vi.fn(async () => undefined),
  pluginFailed: vi.fn(async () => "again"),
  pluginCaptured: vi.fn(async () => undefined),
}));
vi.mock("../api/events", async (original) => ({
  ...(await original<typeof import("../api/events")>()),
  onTold: (name: string, fn: (event: { payload: unknown }) => void) => {
    heard.told[name] = fn;
    return Promise.resolve(() => {});
  },
}));
vi.mock("../plugins/running/frame", async (original) => ({
  ...(await original<typeof import("../plugins/running/frame")>()),
  mountPlugin: vi.fn((_into: HTMLElement, plugin: { id: string }) => {
    made.push(plugin.id);
    const call = calls.get(plugin.id) ?? vi.fn().mockResolvedValue(null);
    calls.set(plugin.id, call);
    const bridge = { call, stop: vi.fn(), ...page };
    return { frame: document.createElement("iframe"), bridge, stop: bridge.stop };
  }),
}));

import { type PluginShape, pluginShaped } from "../api/pluginShapes";
import { pluginFailed } from "../api/plugins";
import { setOpen } from "../plugins/kept/opened";
import { BridgeRefusal } from "../plugins/kept/refusal";
import { STARTS_WITHIN_MS } from "../plugins/kept/waits";
import PluginHost from "../plugins/PluginHost";

const plugin = (id: string, granted: readonly string[] = ["mirror.in"]): OpenPlugin => ({
  id,
  name: id,
  contributes: { commands: [], views: [], bars: [], blocks: [] },
  granted,
});
const host = async (...list: OpenPlugin[]) => {
  render(<PluginHost load={() => Promise.resolve(list)} />);
  await act(async () => {});
};
const WITHIN = 10_000;
const piece: PluginShape["piece"] = {
  mirror: "notes",
  of: { place: "inbox", file: "log.jsonl" },
  text: "{}",
  into: "markdown",
};
const asked = (over: Partial<PluginShape> = {}) =>
  act(async () =>
    heard.told.pluginShape?.({
      payload: { ticket: "t1", plugin: "logs", within: WITHIN, piece, ...over },
    }),
  );
const ended = async () => {
  await waitFor(() => expect(pluginShaped).toHaveBeenCalledOnce());
  return vi.mocked(pluginShaped).mock.calls[0];
};
const shape = { items: [{ key: null, text: "Hello", fields: {} }] };

beforeEach(() => {
  vi.clearAllMocks();
  calls.clear();
  made.length = 0;
  page.heard = true;
  page.stopped = false;
});
afterEach(() => {
  cleanup();
  setOpen(null);
});

describe("a piece of a file a plugin turns", () => {
  it.each(["mirror.in", "mirror.out", "mirror.obeyed", "mirror.runnable"])(
    "opens the page of the one that may, out of sight, with %s alone",
    async (permission) => {
      calls.set("logs", vi.fn().mockResolvedValue(shape));
      await host(plugin("logs", [permission]), plugin("other"));
      expect(made).toEqual([]);

      await asked();

      expect(await ended()).toEqual(["logs", "t1", { how: "shaped", said: shape }]);
      expect(made).toEqual(["logs"]);
    },
  );

  it("tells the page the piece and nothing else, with room for it however it is escaped", async () => {
    await host(plugin("logs"));
    await asked();
    await ended();
    const most = Number.POSITIVE_INFINITY;
    expect(calls.get("logs")?.mock.calls).toEqual([
      ["mirror.shape", piece, WITHIN, undefined, most],
    ]);
  });

  it("gives a page that has said nothing yet the time to open", async () => {
    page.heard = false;
    await host(plugin("logs"));
    await asked();
    await ended();
    expect(calls.get("logs")?.mock.calls[0]?.[2]).toBe(STARTS_WITHIN_MS + WITHIN);
  });

  it("answers each turn with what its own plugin said, whichever ends first", async () => {
    let late: (value: unknown) => void = () => {};
    calls.set(
      "logs",
      vi.fn(() => new Promise((done) => (late = done))),
    );
    calls.set("other", vi.fn().mockResolvedValue("theirs"));
    await host(plugin("logs"), plugin("other"));
    await asked();
    await asked({ ticket: "t2", plugin: "other" });
    await act(async () => late(shape));

    expect(vi.mocked(pluginShaped).mock.calls).toEqual([
      ["other", "t2", { how: "shaped", said: "theirs" }],
      ["logs", "t1", { how: "shaped", said: shape }],
    ]);
  });

  it("passes on an answer with nothing in it, for Rust to say so", async () => {
    calls.set("logs", vi.fn().mockResolvedValue(undefined));
    await host(plugin("logs"));
    await asked();
    expect((await ended())?.[2]).toEqual({ how: "shaped", said: null });
  });

  it("says it is off when the plugin is not there or its page is gone", async () => {
    await host(plugin("other"));
    await asked();
    expect((await ended())?.[2]).toEqual({ how: "off" });
    cleanup();

    vi.mocked(pluginShaped).mockClear();
    page.stopped = true;
    await host(plugin("logs"));
    await asked();
    expect((await ended())?.[2]).toEqual({ how: "off" });
    expect(calls.get("logs")).not.toHaveBeenCalled();
  });

  const theirs = (message: string, data?: unknown) =>
    new BridgeRefusal("failed", { theirs: { message, data } });

  it.each([
    [new BridgeRefusal("stopped"), { how: "off" }],
    [new BridgeRefusal("timeout"), { how: "slow" }],
    [new BridgeRefusal("too-big"), { how: "tooLong" }],
    [new BridgeRefusal("busy"), { how: "failed" }],
    [theirs("unfit", { reason: "Not a log" }), { how: "refused", said: "Not a log" }],
    [theirs("unfit"), { how: "failed" }],
    [theirs("boom"), { how: "failed" }],
  ])("after %s says how it ended", async (error, how) => {
    calls.set("logs", vi.fn().mockRejectedValue(error));
    await host(plugin("logs"));
    await asked();
    expect((await ended())?.[2]).toEqual(how);
  });

  it("counts silence against the plugin", async () => {
    calls.set("logs", vi.fn().mockRejectedValue(new BridgeRefusal("timeout")));
    await host(plugin("logs"));
    await asked();
    await ended();
    expect(pluginFailed).toHaveBeenCalledWith("logs", "silent");
  });
});
