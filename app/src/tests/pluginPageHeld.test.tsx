import { act, render, renderHook, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import { t } from "../locales";
import { asksTargets } from "../plugins/asking/linkedAsking";
import { openBridge } from "../plugins/door/bridge";
import { asksPermissions, forgetRequests, REQUEST_METHOD } from "../plugins/door/permissions";
import { ungranted } from "../plugins/kept/bridge";
import { oneGesture } from "../plugins/kept/gesture";
import { onChange } from "../plugins/kept/lacking";
import { pageHeld, usePageHeld } from "../plugins/running/pageHeld";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";

vi.mock("../api/plugins", async (original) => ({
  ...(await original<typeof import("../api/plugins")>()),
  pluginStanding: vi.fn(async () => ({ by: "person", permission: "docs.write", ask: "now" })),
  pluginAssistants: vi.fn(async () => null),
  pluginSaidNo: vi.fn(async () => undefined),
}));
vi.mock("../api/pluginKeeping", async (original) => ({
  ...(await original<typeof import("../api/pluginKeeping")>()),
  pluginConfigure: vi.fn(async () => undefined),
}));

const plugin = (over: Partial<OpenPlugin> = {}): OpenPlugin => ({
  id: "ideas",
  print: "a",
  name: "Ideas",
  provenance: "reviewed",
  contributes: { commands: [], views: [], bars: [], blocks: [] },
  granted: ["docs.read"],
  off: [{ id: "docs.write", unasked: true }, { id: "ui.copy" }],
  hears: ["docs"],
  ...over,
});

const given = plugin({ granted: ["docs.read", "docs.write"], off: [{ id: "ui.copy" }] });

beforeEach(() => forgetRequests());

describe("a page as the permissions of its plugin change", () => {
  it("goes on with what it asked for, and may use it at once", () => {
    const held = pageHeld(plugin());
    held.onPermission("docs.write");

    expect(held.takes(given)).toBe(true);
    expect(held.grants.has("docs.write")).toBe(true);
    expect(held.plugin.granted).toEqual(given.granted);
    expect(held.off).toEqual([{ id: "ui.copy" }]);
  });

  it("starts again with what it did not ask for", () => {
    expect(pageHeld(plugin()).takes(given)).toBe(false);
    const another = pageHeld(plugin());
    another.onPermission("ui.copy");
    expect(another.takes(given)).toBe(false);
    expect(another.grants.has("docs.write")).toBe(false);
  });

  it("starts again when one is taken away, or it is another version, whatever it asked for", () => {
    const held = pageHeld(given);
    held.onPermission("docs.read");
    held.onPermission("docs.write");

    expect(held.takes(plugin())).toBe(false);
    expect(held.takes(plugin({ granted: ["docs.write"], off: [{ id: "docs.read" }] }))).toBe(false);
    expect(held.takes({ ...given, print: "b" })).toBe(false);
    expect(held.takes({ ...given, hears: [] })).toBe(false);
  });

  it("goes on as the person says no, and tells the no from then on", () => {
    const held = pageHeld(plugin());
    expect(ungranted("docs.write", held.off).ask).toBe("now");

    expect(held.takes(plugin({ off: [{ id: "docs.write" }, { id: "ui.copy" }] }))).toBe(true);
    expect(ungranted("docs.write", held.off).ask).toBe("settings");
  });

  it("counts each of two permissions with one name", () => {
    const two = plugin({ granted: ["docs.write"], off: [{ id: "docs.write", unasked: true }] });
    const both = plugin({ granted: ["docs.write", "docs.write"], off: [] });
    const held = pageHeld(two);

    expect(held.takes(both)).toBe(false);
    held.onPermission("docs.write");
    expect(held.takes(both)).toBe(true);
    expect(held.takes(two)).toBe(false);
  });

  it("says when it has to start again, and only then", () => {
    const { result, rerender } = renderHook((one: OpenPlugin | undefined) => usePageHeld(one), {
      initialProps: plugin(),
    });
    const first = result.current.runs;
    rerender(plugin({ name: "Ideas and more" }));
    expect(result.current.runs).toBe(first);

    result.current.held.current?.onPermission("docs.write");
    rerender(given);
    expect(result.current.runs).toBe(first);

    rerender(plugin());
    expect(result.current.runs).not.toBe(first);
    const last = result.current.runs;
    rerender(undefined);
    expect(result.current.held.current).toBeNull();
    expect(result.current.runs, "its page is shut as it goes").not.toBe(last);
    const gone = result.current.runs;
    rerender(undefined);
    expect(result.current.runs).toBe(gone);
    rerender(plugin());
    expect(result.current.runs).not.toBe(gone);
  });

  it("is told of what it was given as it goes on, and of nothing else", () => {
    const heard = vi.fn();
    const deaf = onChange("ideas", heard);
    const { result, rerender } = renderHook((one: OpenPlugin | undefined) => usePageHeld(one), {
      initialProps: plugin(),
    });
    rerender(plugin({ off: [{ id: "docs.write" }, { id: "ui.copy" }] }));
    expect(heard, "a no is what it just heard").not.toHaveBeenCalled();

    result.current.held.current?.onPermission("docs.write");
    rerender(given);
    expect(heard).toHaveBeenCalledOnce();
    rerender({ ...given, name: "Ideas and more" });
    expect(heard).toHaveBeenCalledOnce();
    rerender(plugin());
    expect(heard, "it starts again, and reads what it may do then").toHaveBeenCalledOnce();
    deaf();
  });

  it("goes on in the page that asked, and starts again in another of the same plugin", () => {
    const pages = renderHook(
      (one: OpenPlugin | undefined) => ({ asks: usePageHeld(one), other: usePageHeld(one) }),
      { initialProps: plugin() },
    );
    const runs = () => [pages.result.current.asks.runs, pages.result.current.other.runs];
    const [asks, other] = runs();
    pages.result.current.asks.held.current?.onPermission("docs.write");
    pages.rerender(given);
    expect(runs()).toEqual([asks, other + 1]);
    expect(pages.result.current.other.held.current?.grants.has("docs.write")).toBe(true);

    pages.rerender(plugin());
    expect(runs(), "taken away, both start again").toEqual([asks + 1, other + 2]);
    for (const { held } of [pages.result.current.asks, pages.result.current.other])
      expect(held.current?.grants.has("docs.write")).toBe(false);
  });

  it("asks for its files with any of their permissions given as it goes on", async () => {
    const before = plugin({
      granted: [],
      off: [{ id: "linked.read" }, { id: "linked.write", unasked: true }],
    });
    const held = pageHeld(before);
    const run = vi.fn(async () => "asked");
    const hand = oneGesture();
    const made = asksTargets(held.plugin, hand)["linked.ask"];
    const { port1, port2 } = new MessageChannel();
    const bridge = openBridge(port1, {
      methods: { "linked.ask": { ...made, run } },
      grants: held.grants,
      off: held.off,
    });
    const asks = (id: number) =>
      new Promise<Record<string, unknown>>((done) => {
        port2.onmessage = ({ data }) => done(JSON.parse(data));
        port2.postMessage(JSON.stringify({ jsonrpc: "2.0", id, method: "linked.ask", params: {} }));
      });
    expect(await asks(1)).toHaveProperty("error");

    held.onPermission("linked.write");
    expect(held.takes(plugin({ granted: ["linked.write"], off: [{ id: "linked.read" }] }))).toBe(
      true,
    );
    expect(await asks(2)).toMatchObject({ result: "asked" });
    bridge.stop();
    port2.close();
  });
});

it.each([
  ["pluginNeedsGrantGo", true],
  ["pluginTargetsNo", false],
] as const)(
  "is told of the permission the person went to give, and of no other: %s",
  async (word, yes) => {
    render(<PluginAsking />);
    const hand = oneGesture();
    hand.made();
    const onPermission = vi.fn();
    const methods = asksPermissions("ideas", {
      methods: {},
      grants: new Map(),
      hand,
      onPermission,
    });
    const said = methods[REQUEST_METHOD].run({ method: "docs.update" });
    await screen.findByRole("dialog");
    await act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
    await userEvent.click(screen.getByRole("button", { name: t(word) }));
    await said;
    expect(onPermission.mock.calls).toEqual(yes ? [["docs.write"]] : []);
  },
);
