import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PluginAlarm } from "../api/pluginAlarms";
import type { Kept } from "../api/pluginKeeping";
import type { OpenPlugin } from "../api/pluginOpened";

const calls = vi.hoisted(() => new Map<string, ReturnType<typeof vi.fn>>());
const page = vi.hoisted(() => ({ heard: true, stopped: false }));
const made = vi.hoisted(() => [] as string[]);
const heard = vi.hoisted(() => ({
  told: {} as Record<string, (event: { payload: unknown }) => void>,
}));

vi.mock("../featureFlags", async (original) => ({
  ...(await original<typeof import("../featureFlags")>()),
  PLUGIN_API_NEXT: true,
}));
vi.mock("../api/pluginAlarms", () => ({
  pluginRang: vi.fn(async () => undefined),
  pluginAlarms: vi.fn(async () => ({ alarms: [], lost: false })),
  pluginAlarmTurn: vi.fn(async () => ({ alarms: [], lost: false })),
}));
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
vi.mock("../plugins/frame", async (original) => ({
  ...(await original<typeof import("../plugins/frame")>()),
  mountPlugin: vi.fn((_into: HTMLElement, plugin: { id: string }) => {
    made.push(plugin.id);
    const call = calls.get(plugin.id) ?? vi.fn().mockResolvedValue(null);
    calls.set(plugin.id, call);
    const bridge = { call, stop: vi.fn(), ...page };
    return { frame: document.createElement("iframe"), bridge, stop: bridge.stop };
  }),
}));

import { pluginAlarms, pluginAlarmTurn, pluginRang } from "../api/pluginAlarms";
import { everySo } from "../format";
import { t } from "../locales";
import { CALL_TIMEOUT_MS } from "../plugins/kept/bridge";
import { setOpen } from "../plugins/kept/opened";
import { BridgeRefusal } from "../plugins/kept/refusal";
import { OPENING_MS } from "../plugins/kept/waits";
import PluginHost from "../plugins/PluginHost";
import PluginAlarms from "../ui/PluginAlarms";

const plugin = (id: string, granted: readonly string[] = ["clock.own"]): OpenPlugin => ({
  id,
  name: id,
  contributes: { commands: [], views: [], bars: [], blocks: [] },
  granted,
});
const host = async (...list: OpenPlugin[]) => {
  render(<PluginHost load={() => Promise.resolve(list)} />);
  await act(async () => {});
};
const rang = { ticket: "t1", plugin: "plants", alarm: "water", at: "2026-12-21T09:30", late: true };
const rings = async () => {
  await act(async () => heard.told.pluginRang?.({ payload: rang }));
  await waitFor(() => expect(pluginRang).toHaveBeenCalledOnce());
};
const answers = (call: ReturnType<typeof vi.fn>) => calls.set("plants", call);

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

describe("a time a plugin asked for", () => {
  it("opens its page out of sight, and only its own", async () => {
    await host(plugin("plants"), plugin("other"));
    expect(made).toEqual([]);

    await rings();

    expect(made).toEqual(["plants"]);
    const { ticket: _ticket, plugin: _plugin, ...told } = rang;
    expect(calls.get("plants")).toHaveBeenCalledWith("clock.rang", told, CALL_TIMEOUT_MS);
    expect(pluginRang).toHaveBeenCalledWith("t1", true);
  });

  it("gives a page that has said nothing yet the time to open", async () => {
    page.heard = false;
    await host(plugin("plants"));
    await rings();
    expect(calls.get("plants")?.mock.calls[0]?.[2]).toBe(OPENING_MS);
  });

  it("told again while its page is at it, is one call with one answer for both", async () => {
    let done: (value: unknown) => void = () => {};
    answers(vi.fn(() => new Promise((ends) => (done = ends))));
    await host(plugin("plants"));
    await act(async () => heard.told.pluginRang?.({ payload: rang }));
    await act(async () => heard.told.pluginRang?.({ payload: { ...rang, ticket: "t2" } }));
    expect(calls.get("plants")).toHaveBeenCalledOnce();

    await act(async () => done(null));
    expect(vi.mocked(pluginRang).mock.calls).toEqual([
      ["t1", true],
      ["t2", true],
    ]);
  });

  it("is told again when the plugin is not there or its page had gone", async () => {
    await host(plugin("other"));
    await rings();
    expect(pluginRang).toHaveBeenCalledWith("t1", false);
  });

  it.each([
    ["stopped", false],
    ["busy", false],
    ["timeout", true],
    ["failed", true],
  ] as const)("after %s counts as heard: %s", async (code, was) => {
    answers(vi.fn().mockRejectedValue(new BridgeRefusal(code)));
    await host(plugin("plants"));
    await rings();
    expect(pluginRang).toHaveBeenCalledWith("t1", was);
  });
});

describe("the alarms of a plugin in Settings", () => {
  const water: PluginAlarm = {
    alarm: "water",
    said: "water",
    every: { count: 3, unit: "day" },
    next: "2026-12-21T09:30",
    off: false,
  };
  const listed = (alarms: PluginAlarm[], lost = false) => ({ alarms, lost });
  const show = async (granted: readonly string[] = ["clock.own"]) => {
    const kept = { row: { granted: granted.map((id) => ({ id })) } } as unknown as Kept;
    const failed = vi.fn();
    render(<PluginAlarms id="plants" kept={kept} working={false} onFailed={failed} />);
    await act(async () => {});
    return failed;
  };

  it("say how often and when next, and the person turns each off", async () => {
    vi.mocked(pluginAlarms).mockResolvedValue(listed([water]));
    vi.mocked(pluginAlarmTurn).mockResolvedValue(listed([{ ...water, off: true }]));
    await show();
    expect(screen.getByText(new RegExp(everySo(3, "day")))).toBeTruthy();

    fireEvent.click(screen.getByRole("switch", { name: "water" }));
    await waitFor(() =>
      expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("false"),
    );
    expect(pluginAlarmTurn).toHaveBeenCalledWith("plants", "water", true);
    expect(screen.getByText(new RegExp(t("pluginAlarmOff")))).toBeTruthy();
  });

  it("are not announced once the plugin may not wake", async () => {
    vi.mocked(pluginAlarms).mockResolvedValue(listed([water]));
    await show([]);
    expect(screen.queryByText("water")).toBeNull();
  });

  it("say that some could not be read, even with none left", async () => {
    vi.mocked(pluginAlarms).mockResolvedValue(listed([], true));
    await show();
    expect(screen.getByRole("status").textContent).toBe(t("pluginAlarmsLost"));
  });

  it("are not named when there are none, and one that could not be turned is left as it was", async () => {
    vi.mocked(pluginAlarms).mockResolvedValue(listed([]));
    await show();
    expect(screen.queryByText(t("pluginAlarms"))).toBeNull();
    cleanup();

    vi.mocked(pluginAlarms).mockResolvedValue(listed([water]));
    vi.mocked(pluginAlarmTurn).mockRejectedValue({ code: "unwritable" });
    const failed = await show();
    fireEvent.click(screen.getByRole("switch"));
    await waitFor(() => expect(failed).toHaveBeenCalled());
    expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("true");
  });
});
