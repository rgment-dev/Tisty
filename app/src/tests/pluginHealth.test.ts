import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginAnswered: vi.fn(async () => undefined),
  pluginFailed: vi.fn(),
  pluginWorked: vi.fn(async () => undefined),
  pluginsOpen: vi.fn(async () => []),
  officialsWent: vi.fn(async () => []),
}));

import {
  officialsWent,
  pluginAnswered,
  pluginFailed,
  pluginsOpen,
  pluginWorked,
} from "../api/plugins";
import type { Bridge } from "../plugins/kept/bridge";
import { openPlugins, setOpen } from "../plugins/kept/opened";
import { BridgeRefusal } from "../plugins/kept/refusal";
import {
  counted,
  failed,
  faultOf,
  held,
  PING_METHOD,
  reopened,
  watched,
  worked,
} from "../plugins/running/health";
import { tellWent, useAllWent } from "../plugins/running/went";

const plugin = (id: string): OpenPlugin => ({
  id,
  name: id,
  contributes: { commands: [], views: [], bars: [], blocks: [] },
  granted: [],
});

const told = vi.mocked(pluginFailed);

beforeEach(() => {
  told.mockReset();
  vi.mocked(pluginWorked).mockClear();
  vi.mocked(pluginAnswered).mockClear();
  setOpen([plugin("kanban-board"), plugin("calendar-view")]);
});

afterEach(() => {
  setOpen(null);
  tellWent([]);
  vi.useRealTimers();
});

describe("failed", () => {
  it("stops every frame of a plugin Rust stopped and takes it out of the window", async () => {
    told.mockResolvedValue("stopped");
    const [first, second, other] = [vi.fn(), vi.fn(), vi.fn()];
    held("kanban-board", first);
    held("kanban-board", second);
    held("calendar-view", other);

    await failed("kanban-board", "silent");

    expect(told).toHaveBeenCalledWith("kanban-board", "silent");
    expect(first).toHaveBeenCalledTimes(1);
    expect(second).toHaveBeenCalledTimes(1);
    expect(other).not.toHaveBeenCalled();
    expect(openPlugins().map((one) => one.id)).toEqual(["calendar-view"]);
  });

  it("keeps the plugin when Rust says to go on", async () => {
    told.mockResolvedValue("again");
    const stop = vi.fn();
    const letGo = held("kanban-board", stop);

    await failed("kanban-board", "unreadable");

    expect(stop).not.toHaveBeenCalled();
    expect(openPlugins()).toHaveLength(2);
    letGo();
  });

  it("opens a restored official again from what Rust lists", async () => {
    told.mockResolvedValue("restored");
    vi.mocked(pluginsOpen).mockResolvedValueOnce([plugin("brainsty")]);
    const stop = vi.fn();
    held("brainsty", stop);

    await failed("brainsty", "silent");

    expect(stop).toHaveBeenCalledTimes(1);
    expect(openPlugins().map((one) => one.id)).toEqual(["brainsty"]);
  });

  it("does not stop a frame that was let go", async () => {
    told.mockResolvedValue("stopped");
    const stop = vi.fn();
    held("kanban-board", stop)();

    await failed("kanban-board", "silent");

    expect(stop).not.toHaveBeenCalled();
  });

  it("leaves the window as it was when Rust cannot be told", async () => {
    told.mockRejectedValue("denied");

    await expect(failed("kanban-board", "flooded")).resolves.toBe(false);
    expect(openPlugins()).toHaveLength(2);
  });
});

describe("reopened", () => {
  it("asks for the list again, stops the frames of a plugin that left it and keeps the others", async () => {
    vi.mocked(pluginsOpen).mockResolvedValueOnce([plugin("calendar-view")]);
    const [gone, goneToo, stays] = [vi.fn(), vi.fn(), vi.fn()];
    const letGo = [
      held("kanban-board", gone),
      held("kanban-board", goneToo),
      held("calendar-view", stays),
    ];

    await reopened();

    expect(pluginsOpen).toHaveBeenCalled();
    expect(gone).toHaveBeenCalledTimes(1);
    expect(goneToo).toHaveBeenCalledTimes(1);
    expect(stays).not.toHaveBeenCalled();
    expect(openPlugins().map((one) => one.id)).toEqual(["calendar-view"]);
    for (const done of letGo) done();
  });

  it("hears with the list which officials the person turned off, and that they are back, with no restart", async () => {
    const { result } = renderHook(() => useAllWent().includes("brainsty"));
    vi.mocked(officialsWent).mockResolvedValueOnce(["brainsty"]);
    await act(reopened);
    expect(result.current).toBe(true);

    await act(reopened);
    expect(result.current).toBe(false);
  });

  it("keeps what it knew of them when Rust does not answer", async () => {
    tellWent(["brainsty"]);
    vi.mocked(officialsWent).mockRejectedValueOnce(new Error("no"));
    await reopened();
    expect(renderHook(() => useAllWent()).result.current).toContain("brainsty");
  });

  it("stops nothing when every plugin with a frame is still listed", async () => {
    vi.mocked(pluginsOpen).mockResolvedValueOnce([plugin("kanban-board"), plugin("calendar-view")]);
    const stop = vi.fn();
    const letGo = held("kanban-board", stop);

    await reopened();

    expect(stop).not.toHaveBeenCalled();
    expect(openPlugins()).toHaveLength(2);
    letGo();
  });
});

describe("faultOf", () => {
  it("counts silence and garbage, and nothing a plugin answered or Tisty refused", () => {
    expect(faultOf(new BridgeRefusal("timeout"))).toBe("silent");
    expect(faultOf(new BridgeRefusal("invalid"))).toBe("unreadable");
    for (const code of ["failed", "denied", "unknown", "busy", "stopped"] as const) {
      expect(faultOf(new BridgeRefusal(code))).toBeUndefined();
    }
    expect(faultOf(null)).toBeUndefined();
    expect(faultOf("timeout")).toBeUndefined();
  });
});

describe("worked", () => {
  it("tells Rust, and an error there changes nothing", async () => {
    vi.mocked(pluginWorked).mockRejectedValueOnce("denied");
    worked("kanban-board");
    await Promise.resolve();
    expect(pluginWorked).toHaveBeenCalledWith("kanban-board");
  });
});

describe("watched", () => {
  function bridgeThat(answer: () => Promise<unknown>, heard = true) {
    const call = vi.fn(answer);
    const bridge: Bridge = {
      call,
      stop: vi.fn(),
      stopped: false,
      heard,
      usedAt: Number.NEGATIVE_INFINITY,
    };
    return { bridge, call };
  }

  it("asks a frame that talks to Tisty, and counts it silent when nothing comes back", async () => {
    vi.useFakeTimers();
    told.mockResolvedValue("again");
    const { bridge, call } = bridgeThat(() => Promise.reject(new BridgeRefusal("timeout")));
    const stop = watched("kanban-board", bridge, 1_000, 500);

    await vi.advanceTimersByTimeAsync(1_000);

    expect(call).toHaveBeenCalledWith(PING_METHOD, null, 500, expect.any(Function));
    expect(told).toHaveBeenCalledWith("kanban-board", "missed");
    stop();
  });

  it("takes any answer, even a refusal, as the frame being there, and never as work done", async () => {
    vi.useFakeTimers();
    const { bridge } = bridgeThat(() => Promise.reject(new BridgeRefusal("failed")));
    const stop = watched("kanban-board", bridge, 1_000, 500);

    await vi.advanceTimersByTimeAsync(3_000);

    expect(told).not.toHaveBeenCalled();
    expect(pluginWorked).not.toHaveBeenCalled();
    stop();
  });

  it("takes back the pings it missed once the frame answers one, and only once", async () => {
    vi.useFakeTimers();
    told.mockResolvedValue("again");
    let there = false;
    const { bridge } = bridgeThat(() =>
      there ? Promise.resolve(null) : Promise.reject(new BridgeRefusal("timeout")),
    );
    const stop = watched("kanban-board", bridge, 1_000, 500);

    await vi.advanceTimersByTimeAsync(2_000);
    expect(pluginAnswered).not.toHaveBeenCalled();
    there = true;
    await vi.advanceTimersByTimeAsync(3_000);

    expect(pluginAnswered).toHaveBeenCalledExactlyOnceWith("kanban-board", 2);
    expect(pluginWorked).not.toHaveBeenCalled();
    stop();
  });

  it("takes back a ping whose answer came late, before the next one is due", async () => {
    vi.useFakeTimers();
    told.mockResolvedValue("again");
    const { bridge, call } = bridgeThat(() => Promise.reject(new BridgeRefusal("timeout")));
    const stop = watched("kanban-board", bridge, 1_000, 500);

    await vi.advanceTimersByTimeAsync(1_000);
    const [, , , late] = call.mock.calls[0] as unknown as Parameters<Bridge["call"]>;
    late?.();
    await vi.advanceTimersByTimeAsync(100);

    expect(pluginAnswered).toHaveBeenCalledExactlyOnceWith("kanban-board", 1);
    stop();
  });

  it("never asks a frame that has not talked to Tisty", async () => {
    vi.useFakeTimers();
    const { bridge, call } = bridgeThat(() => Promise.resolve(null), false);
    const stop = watched("quiet-plugin", bridge, 1_000, 500);

    await vi.advanceTimersByTimeAsync(5_000);

    expect(call).not.toHaveBeenCalled();
    stop();
  });

  it("stops asking once let go", async () => {
    vi.useFakeTimers();
    const { bridge, call } = bridgeThat(() => Promise.resolve(null));
    watched("kanban-board", bridge, 1_000, 500)();

    await vi.advanceTimersByTimeAsync(5_000);

    expect(call).not.toHaveBeenCalled();
  });
});

describe("held", () => {
  it("lets a frame go without touching the others of its plugin", async () => {
    told.mockResolvedValue("stopped");
    const [first, second] = [vi.fn(), vi.fn()];
    const letGo = held("kanban-board", first);
    held("kanban-board", second);
    letGo();
    letGo();

    await failed("kanban-board", "silent");

    expect(first).not.toHaveBeenCalled();
    expect(second).toHaveBeenCalledTimes(1);
  });
});

describe("counted", () => {
  const talking = (stopped = false, heard = true): Bridge => ({
    call: vi.fn(),
    stop: vi.fn(),
    stopped,
    heard,
    usedAt: Number.NEGATIVE_INFINITY,
  });

  it("counts silence and garbage from a frame that talks", () => {
    expect(counted(talking(), new BridgeRefusal("timeout"))).toBe("silent");
    expect(counted(talking(), new BridgeRefusal("invalid"))).toBe("unreadable");
  });

  it("counts nothing Tisty refused or the plugin answered", () => {
    for (const code of ["denied", "unknown", "busy", "failed", "stopped"] as const) {
      expect(counted(talking(), new BridgeRefusal(code)), code).toBeUndefined();
    }
    expect(counted(talking(), new Error("boom"))).toBeUndefined();
    expect(counted(talking(), null)).toBeUndefined();
  });

  it("counts nothing from a frame that never talked or one the window let go", () => {
    expect(counted(talking(false, false), new BridgeRefusal("timeout"))).toBe(undefined);
    expect(counted(talking(true), new BridgeRefusal("timeout"))).toBeUndefined();
  });
});

describe("watched answered", () => {
  it("counts a ping answered with garbage as unreadable, and one answered well as nothing", async () => {
    vi.useFakeTimers();
    told.mockResolvedValue("again");
    const call = vi
      .fn()
      .mockRejectedValueOnce(new BridgeRefusal("invalid"))
      .mockResolvedValue(null);
    const bridge: Bridge = {
      call,
      stop: vi.fn(),
      stopped: false,
      heard: true,
      usedAt: Number.NEGATIVE_INFINITY,
    };
    const stop = watched("kanban-board", bridge, 1_000, 500);

    await vi.advanceTimersByTimeAsync(3_000);

    expect(told).toHaveBeenCalledTimes(1);
    expect(told).toHaveBeenCalledWith("kanban-board", "unreadable");
    expect(pluginAnswered).not.toHaveBeenCalled();
    expect(pluginWorked).not.toHaveBeenCalled();
    stop();
  });

  it("does not count a ping that finds the bridge already stopped", async () => {
    vi.useFakeTimers();
    const call = vi.fn().mockRejectedValue(new BridgeRefusal("stopped"));
    const bridge: Bridge = {
      call,
      stop: vi.fn(),
      stopped: true,
      heard: true,
      usedAt: Number.NEGATIVE_INFINITY,
    };
    const stop = watched("kanban-board", bridge, 1_000, 500);

    await vi.advanceTimersByTimeAsync(3_000);

    expect(call).not.toHaveBeenCalled();
    expect(told).not.toHaveBeenCalled();
    stop();
  });
});
