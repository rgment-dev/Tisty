import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Listener } from "../plugins/running/events";

type Page = { call: (method: string, said: unknown) => Promise<void> };
const { watches, runs, stops } = vi.hoisted(() => ({
  watches: vi.fn(),
  runs: vi.fn(),
  stops: vi.fn(),
}));
vi.mock("../plugins/calls/live/live", () => ({ WATCH_METHOD: "live.watch", watches }));

import { type EventKind, openHall } from "../plugins/running/events";
import { watching } from "../plugins/running/quietly";

const pages: Page[] = [];
const heard: unknown[] = [];
const listener = (plugin: string, hears: EventKind[]): Listener => ({
  plugin,
  hears: new Set(hears),
  bridge: {
    call: (async (_: string, said: unknown) => void heard.push(said)) as never,
    stopped: false,
    heard: true,
  },
});
const says = (kind: string, value: unknown = null) =>
  pages[0].call("live.changed", { kind, value });

beforeEach(() => {
  vi.useFakeTimers();
  pages.length = 0;
  heard.length = 0;
  stops.mockReset();
  runs.mockReset().mockResolvedValue({ watch: "w-1" });
  watches.mockReset().mockImplementation((_plugin, _wiring, page: () => Page) => {
    pages.push(page());
    return { methods: { "live.watch": { run: runs } }, stop: stops };
  });
});
afterEach(() => vi.useRealTimers());

describe("a kind the plugin hears by what it would read", () => {
  it("is told, without a name or a number, only when that answer is another", async () => {
    const hall = watching(openHall());
    hall.join("one", listener("acme", ["reviews"]));
    expect(runs).toHaveBeenCalledWith({ method: "reviews.list" });

    await says("whole", ["a"]);
    await says("whole", ["a"]);
    await vi.advanceTimersByTimeAsync(0);
    expect(heard).toEqual([]);

    await says("whole", ["b"]);
    await vi.advanceTimersByTimeAsync(0);
    expect(heard).toEqual([{ kind: "reviews", items: [], more: true }]);

    await says("over");
    await vi.advanceTimersByTimeAsync(0);
    expect(heard).toHaveLength(1);
  });

  it("is watched again once it ended or could not be read, and told only if it is another by then", async () => {
    const hall = watching(openHall());
    hall.join("one", listener("acme", ["reviews"]));
    await says("whole", ["a"]);
    for (const code of ["failed", "full", "stopped"]) runs.mockRejectedValueOnce({ code });
    await says("over");
    await vi.advanceTimersByTimeAsync(120_000);
    expect(runs).toHaveBeenCalledTimes(5);
    await says("whole", ["a"]);
    await vi.advanceTimersByTimeAsync(0);
    expect(heard).toEqual([]);
    await says("over");
    await vi.advanceTimersByTimeAsync(5_000);
    await says("whole", ["b"]);
    await vi.advanceTimersByTimeAsync(0);
    expect(heard).toHaveLength(1);
  });

  it("is told when it is first read long after the page read it by itself", async () => {
    const hall = watching(openHall());
    hall.join("one", listener("acme", ["reviews"]));
    await vi.advanceTimersByTimeAsync(6_000);
    await says("whole", ["b"]);
    await vi.advanceTimersByTimeAsync(0);
    expect(heard).toHaveLength(1);
  });

  it("asks for nothing more once its last page left", async () => {
    const hall = watching(openHall());
    const leaves = hall.join("one", listener("acme", ["reviews"]));
    leaves();
    await says("over");
    await vi.advanceTimersByTimeAsync(600_000);
    expect(runs).toHaveBeenCalledTimes(1);
  });

  it("is read once for every page of a plugin, until the last one leaves", () => {
    const hall = watching(openHall());
    const leaves = ["one", "two"].map((id) => hall.join(id, listener("acme", ["mirrors"])));
    expect(watches).toHaveBeenCalledTimes(1);

    leaves[0]();
    leaves[0]();
    expect(stops).not.toHaveBeenCalled();
    leaves[1]();
    expect(stops).toHaveBeenCalledTimes(1);
    expect(hall.listening).toBe(0);
  });

  it("is not read for who does not hear it, nor again for who may not read it", async () => {
    const hall = watching(openHall());
    hall.join("one", listener("acme", ["tasks", "docs"]));
    expect(watches).not.toHaveBeenCalled();

    runs.mockRejectedValue({ code: "denied" });
    hall.join("two", listener("acme", ["reviews"]));
    await vi.advanceTimersByTimeAsync(60_000);
    expect(runs).toHaveBeenCalledTimes(1);

    runs.mockRejectedValueOnce({ code: "busy" }).mockResolvedValue({ watch: "w-1" });
    hall.join("three", listener("acme", ["mirrors"]));
    await vi.advanceTimersByTimeAsync(6_000);
    expect(runs).toHaveBeenCalledTimes(3);
  });
});
