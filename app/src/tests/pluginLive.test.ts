import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

type Said = { payload: unknown };
const { heard, watch, watched, judged, unwatch, cancel } = vi.hoisted(() => ({
  heard: new Map<string, Set<(said: Said) => void>>(),
  watch: vi.fn(),
  watched: vi.fn(),
  judged: vi.fn(),
  unwatch: vi.fn(async () => undefined),
  cancel: vi.fn(async () => undefined),
}));
vi.mock("../api/plugins", async (real) => ({
  ...(await real<typeof import("../api/plugins")>()),
  pluginWatch: watch,
  pluginWatched: watched,
  pluginWatchJudged: judged,
  pluginUnwatch: unwatch,
  pluginCancel: cancel,
}));
vi.mock("../api/events", () => ({
  onToldHere: async (word: string, then: (said: Said) => void) => {
    const all = heard.get(word) ?? new Set();
    heard.set(word, all.add(then));
    return () => {
      all.delete(then);
      if (all.size === 0) heard.delete(word);
    };
  },
}));

import { MOST_WATCHED, watches } from "../plugins/calls/live/live";
import { brought } from "../plugins/door/methods";
import { groupsDrawn, setGroups } from "../plugins/kept/linksSeen";
import type { Methods } from "../plugins/kept/method";
import { BridgeRefusal } from "../plugins/kept/refusal";
import { unsettled } from "../saving";

const move = (area = "tasks", plugin: string | null = null) => {
  for (const one of heard.get("pluginMoved") ?? []) one({ payload: { area, plugin } });
};
const whole = (value: unknown) => ({ kind: "whole", value });
const refusal = (message: string) => ({ code: 1, message });
const last = <T>(all: readonly T[]): T => all[all.length - 1];
const readable = { run: async () => null, permission: "tasks.read" };
const methods: Methods = {
  "tasks.list": readable,
  "docs.draw": readable,
  "links.getNetwork": readable,
};

const page = () => {
  const call = vi.fn(async (..._: unknown[]): Promise<unknown> => null);
  const live = watches("acme", { methods }, () => ({ call, stopped: false }), brought);
  const told = () => call.mock.calls.map(([, args]) => args);
  const run = (name: string, args: unknown, signal?: AbortSignal) =>
    live.methods[name].run(args, signal);
  return { call, live, told, run };
};
const begun = async (one: ReturnType<typeof page>, method = "tasks.list") => {
  const said = await one.run("live.watch", { method });
  await vi.advanceTimersByTimeAsync(1);
  return said;
};

let pages: { stop: () => void }[] = [];
const opened = () => {
  const one = page();
  pages.push(one.live);
  return one;
};

beforeEach(() => {
  vi.useFakeTimers();
  watch.mockReset().mockResolvedValue(["tasks", "docs"]);
  judged.mockReset().mockResolvedValue(undefined);
  watched.mockReset().mockResolvedValue(whole(["a"]));
});
afterEach(() => {
  for (const one of pages) one.stop();
  pages = [];
  vi.useRealTimers();
});

describe("what a page watches", () => {
  it("comes whole at first and again each time it changes", async () => {
    const one = opened();
    await expect(begun(one)).resolves.toEqual({ watch: "w-1" });
    expect(one.told()).toEqual([{ watch: "w-1", kind: "whole", value: ["a"] }]);
    watched.mockResolvedValue(whole(["a", "b"]));
    move();
    await vi.advanceTimersByTimeAsync(300);
    expect(last(one.told())).toEqual({ watch: "w-1", kind: "whole", value: ["a", "b"] });
    expect(one.call).toHaveBeenCalledTimes(2);
  });

  it("waits for room in a crowded page, as whatever only reads, and is never refused as busy", () => {
    const { methods: own } = opened().live;
    expect(Object.entries(own).map(([name, { waits }]) => [name, waits])).toEqual([
      ["live.watch", true],
      ["live.drop", true],
    ]);
  });

  it("never says that somebody pressed for it, the first time or any other", async () => {
    const one = opened();
    await begun(one);
    move();
    await vi.advanceTimersByTimeAsync(300);
    expect(watched).toHaveBeenCalledTimes(2);
    for (const said of watched.mock.calls) expect(said).toHaveLength(4);
  });

  it("says nothing of a change that leaves it as it was, nor of another plugin's", async () => {
    const one = opened();
    await begun(one);
    watched.mockResolvedValue(null);
    move();
    move("tasks", "other");
    move("store");
    await vi.advanceTimersByTimeAsync(1_000);
    expect(one.call).toHaveBeenCalledTimes(1);
    expect(watched).toHaveBeenCalledTimes(2);
  });

  it("hears a thousand changes as one, with the last of all", async () => {
    const one = opened();
    await begun(one);
    let answers = () => {};
    one.call.mockImplementationOnce(
      () =>
        new Promise((done) => {
          answers = () => done(null);
        }),
    );
    let now = 0;
    watched.mockImplementation(async () => whole([now]));
    now = 1;
    move();
    await vi.advanceTimersByTimeAsync(300);
    for (now = 2; now < 1_002; now += 1) move();
    await vi.advanceTimersByTimeAsync(5_000);
    expect(one.call).toHaveBeenCalledTimes(2);
    answers();
    await vi.advanceTimersByTimeAsync(5_000);
    expect(one.call).toHaveBeenCalledTimes(3);
    expect(last(one.told())).toMatchObject({ value: [1_002] });
  });

  it("is over at once when it may no longer be read", async () => {
    const one = opened();
    await begun(one);
    watched.mockRejectedValue(refusal("denied"));
    move();
    await vi.advanceTimersByTimeAsync(1);
    expect(last(one.told())).toEqual({ watch: "w-1", kind: "over", value: null });
    expect(unwatch).toHaveBeenCalled();
    expect(heard.size).toBe(0);
    watched.mockClear();
    move();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(watched).not.toHaveBeenCalled();
  });

  it("is asked for again, further apart each time, while Tisty is only busy", async () => {
    const one = opened();
    await begun(one);
    watched.mockRejectedValue(refusal("busy"));
    move();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(watched.mock.calls.length).toBeLessThan(10);
    watched.mockResolvedValue(whole(["late"]));
    await vi.advanceTimersByTimeAsync(31_000);
    expect(last(one.told())).toMatchObject({ kind: "whole", value: ["late"] });
  });

  it("never says again what the page has, however often it was refused meanwhile", async () => {
    const one = opened();
    await begun(one);
    watched.mockRejectedValueOnce(refusal("busy")).mockResolvedValue(null);
    move();
    await vi.advanceTimersByTimeAsync(5_000);
    expect(watched.mock.calls.slice(1).map(([, , , afresh]) => afresh)).toEqual([false, false]);
    expect(one.call).toHaveBeenCalledTimes(1);
  });

  it("is refused as the call itself is, and leaves nothing watched", async () => {
    const one = opened();
    watch.mockRejectedValueOnce(refusal("unfit"));
    await expect(one.run("live.watch", { method: "tasks.list" })).rejects.toMatchObject({
      code: "unfit",
    });
    watched.mockRejectedValueOnce(refusal("missing"));
    await expect(one.run("live.watch", { method: "tasks.list" })).rejects.toMatchObject({
      code: "missing",
    });
    expect(heard.size).toBe(0);
    watch.mockClear();
    for (const method of ["network.fetch", "toString", "docs.get"])
      await expect(one.run("live.watch", { method })).rejects.toMatchObject({ code: "unfit" });
    await expect(one.run("live.watch", { method: 1 })).rejects.toBeInstanceOf(BridgeRefusal);
    await expect(one.run("live.watch", { method: "tasks.list", more: 1 })).rejects.toBeInstanceOf(
      BridgeRefusal,
    );
    expect(watch).not.toHaveBeenCalled();
  });

  it("is let go of when dropped, and with the page", async () => {
    const one = opened();
    await begun(one);
    await begun(one);
    await one.run("live.drop", { watch: "w-1" });
    await one.run("live.drop", { watch: "w-1" });
    move();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(one.told().filter((said) => (said as { watch: string }).watch === "w-1")).toHaveLength(
      1,
    );
    one.live.stop();
    expect(unwatch).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(1);
    expect(heard.size).toBe(0);
  });

  it("never outlives a page that closed while it was being read", async () => {
    const one = opened();
    let answers = (_: unknown) => {};
    watched.mockReturnValueOnce(
      new Promise((done) => {
        answers = done;
      }),
    );
    const asked = one.run("live.watch", { method: "tasks.list" });
    const refused = expect(asked).rejects.toMatchObject({ code: "stopped" });
    await vi.advanceTimersByTimeAsync(1);
    one.live.stop();
    answers(whole(["a"]));
    await refused;
    await vi.advanceTimersByTimeAsync(1_000);
    expect(one.call).not.toHaveBeenCalled();
    expect(cancel).toHaveBeenCalled();
    expect(heard.size).toBe(0);
  });

  it("is told apart by the window when the window finishes it", async () => {
    const one = opened();
    const drawn = { items: [], next: null };
    watched.mockResolvedValue(whole(drawn));
    await one.run("live.watch", { method: "docs.draw", args: { id: "x" } });
    await vi.waitFor(() => expect(one.call).toHaveBeenCalledTimes(1));
    move();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(last(watched.mock.calls)[3]).toBe(true);
    expect(one.call).toHaveBeenCalledTimes(1);
  });

  it("is told again when a list is renamed, though the core says the same", async () => {
    let name = "Old";
    setGroups(() => [{ id: "g", name, color: null, agents: false }]);
    const one = opened();
    watched.mockResolvedValue(whole({ nodes: [{ id: "n", group: "g" }] }));
    await one.run("live.watch", { method: "links.getNetwork" });
    await vi.waitFor(() => expect(one.call).toHaveBeenCalledTimes(1));
    groupsDrawn();
    name = "New";
    groupsDrawn();
    await vi.waitFor(() => expect(one.call).toHaveBeenCalledTimes(2));
    expect(last(one.told())).toMatchObject({ value: { groups: [{ name: "New" }] } });
    setGroups(null);
  });

  it("says nothing more once it was dropped, not even the first answer", async () => {
    const one = opened();
    await one.run("live.watch", { method: "tasks.list" });
    await one.run("live.drop", { watch: "w-1" });
    await vi.advanceTimersByTimeAsync(1_000);
    expect(one.call).not.toHaveBeenCalled();
  });

  it("has a limit for each page", async () => {
    const one = opened();
    for (let n = 0; n < MOST_WATCHED; n += 1) await one.run("live.watch", { method: "tasks.list" });
    await expect(one.run("live.watch", { method: "tasks.list" })).rejects.toMatchObject({
      code: "full",
    });
    await expect(opened().run("live.watch", { method: "tasks.list" })).resolves.toBeTruthy();
  });

  it("tells the first answer before what moved while the page was given its name", async () => {
    const one = opened();
    watched.mockResolvedValueOnce(whole(["first"])).mockResolvedValue(null);
    await one.run("live.watch", { method: "tasks.list" });
    move();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(one.told()).toEqual([{ watch: "w-1", kind: "whole", value: ["first"] }]);
  });

  it("begins as many at once as a page may have", async () => {
    const one = opened();
    const all = Array.from({ length: MOST_WATCHED }, () =>
      one.run("live.watch", { method: "tasks.list" }),
    );
    await expect(Promise.all(all)).resolves.toHaveLength(MOST_WATCHED);
  });

  it("never tells what was read under a permission taken back meanwhile", async () => {
    const one = opened();
    await begun(one);
    let answers = (_: unknown) => {};
    watched.mockReturnValueOnce(
      new Promise((done) => {
        answers = done;
      }),
    );
    move();
    await vi.advanceTimersByTimeAsync(1);
    move("reach", "acme");
    watched.mockRejectedValue(refusal("denied"));
    answers(whole(["secret"]));
    await vi.advanceTimersByTimeAsync(5_000);
    expect(one.told()).toHaveLength(2);
    expect(last(one.told())).toMatchObject({ kind: "over" });
  });

  it("is over at once while it rests or the page is slow, and however busy the page is", async () => {
    const one = opened();
    await begun(one);
    watched.mockImplementationOnce(async () => {
      await new Promise((done) => setTimeout(done, 5_000));
      return whole(["b"]);
    });
    one.call.mockImplementationOnce(() => new Promise(() => {}));
    move();
    await vi.advanceTimersByTimeAsync(5_001);
    expect(last(one.told())).toMatchObject({ value: ["b"] });
    watched.mockRejectedValue(refusal("denied"));
    one.call.mockRejectedValueOnce(new BridgeRefusal("busy"));
    move("reach", "acme");
    await vi.advanceTimersByTimeAsync(1);
    expect(last(one.told())).toMatchObject({ kind: "over" });
    await vi.advanceTimersByTimeAsync(1_001);
    expect(one.told().slice(-2)).toMatchObject([{ kind: "over" }, { kind: "over" }]);
    expect(one.call).toHaveBeenCalledTimes(4);
  });

  it("is over at once though another long read of the same plugin is under way", async () => {
    const one = opened();
    await begun(one);
    await begun(one);
    let answers = (_: unknown) => {};
    watched.mockReturnValueOnce(
      new Promise((done) => {
        answers = done;
      }),
    );
    move();
    await vi.advanceTimersByTimeAsync(1);
    judged.mockImplementation(async (_, key) => {
      if (key === watched.mock.calls[1][1]) throw refusal("denied");
    });
    move("reach", "acme");
    await vi.advanceTimersByTimeAsync(1);
    expect(last(one.told())).toEqual({ watch: "w-2", kind: "over", value: null });
    answers(null);
  });

  it("reads again at first, and never answers busy, when its reach moves as it is read", async () => {
    const one = opened();
    let times = 0;
    watched.mockImplementation(async () => {
      times += 1;
      if (times < 3) move("reach", "acme");
      return times === 1 ? whole(["a"]) : null;
    });

    await expect(begun(one)).resolves.toEqual({ watch: "w-1" });

    expect(times).toBe(3);
    expect(one.told()).toEqual([{ watch: "w-1", kind: "whole", value: ["a"] }]);
  });

  it("still refuses at first what it may no longer read", async () => {
    const one = opened();
    watched.mockImplementationOnce(async () => {
      move("reach", "acme");
      return whole(["a"]);
    });
    watched.mockRejectedValue(refusal("denied"));

    await expect(begun(one)).rejects.toMatchObject({ code: "denied" });
    expect(one.told()).toEqual([]);
  });

  it("tells once what it read while its reach moved, if it may still read it", async () => {
    const one = opened();
    await begun(one);
    let answers = (_: unknown) => {};
    watched
      .mockReturnValueOnce(
        new Promise((done) => {
          answers = done;
        }),
      )
      .mockResolvedValue(null);
    move();
    await vi.advanceTimersByTimeAsync(1);
    move("reach", "acme");
    answers(null);
    await vi.advanceTimersByTimeAsync(5_000);
    expect(one.call).toHaveBeenCalledTimes(1);
    watched.mockReset().mockReturnValueOnce(
      new Promise((done) => {
        answers = done;
      }),
    );
    watched.mockResolvedValue(null);
    move();
    await vi.advanceTimersByTimeAsync(1);
    move("reach", "acme");
    answers(whole(["b"]));
    await vi.advanceTimersByTimeAsync(5_000);
    expect(one.told().slice(1)).toEqual([{ watch: "w-1", kind: "whole", value: ["b"] }]);
  });

  it("never counts as something being saved, nor takes a name another page had", async () => {
    const one = opened();
    let answers = (_: unknown) => {};
    watched.mockReturnValueOnce(
      new Promise((done) => {
        answers = done;
      }),
    );
    const asked = one.run("live.watch", { method: "tasks.list" });
    await vi.advanceTimersByTimeAsync(1);
    expect(watched).toHaveBeenCalled();
    expect(unsettled()).toBe(false);
    expect(watched.mock.calls[0][1]).toMatch(/^[0-9a-f]{32}$/);
    answers(whole(["a"]));
    await asked;
  });

  it("waits for a slow page instead of piling up behind it", async () => {
    const one = opened();
    await begun(one);
    let late = () => {};
    one.call.mockImplementationOnce(async (...said) => {
      late = said[3] as () => void;
      throw new BridgeRefusal("timeout");
    });
    move();
    await vi.advanceTimersByTimeAsync(300);
    move();
    await vi.advanceTimersByTimeAsync(10_000);
    expect(one.call).toHaveBeenCalledTimes(2);
    late();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(one.call).toHaveBeenCalledTimes(3);
  });

  const more = (value: unknown) => ({ kind: "more", value });
  // As the core answers: whole when asked afresh, and otherwise only what is new.
  const core = () => {
    const all = ["a"];
    let sent = 0;
    watched.mockImplementation(async (_plugin, _key, _call, afresh) => {
      const fresh = all.slice(sent);
      sent = all.length;
      if (afresh) return whole([...all]);
      return fresh.length > 0 ? more(fresh) : null;
    });
    return all;
  };

  it("comes whole again when the page answered it with an error, and never as more with a gap", async () => {
    const all = core();
    const one = opened();
    await begun(one);
    all.push("b");
    one.call.mockRejectedValueOnce(new BridgeRefusal("failed"));
    move();
    await vi.advanceTimersByTimeAsync(300);
    expect(last(one.told())).toMatchObject({ kind: "more", value: ["b"] });
    all.push("c");
    move();
    await vi.advanceTimersByTimeAsync(3_000);
    expect(one.told().slice(2)).toEqual([{ watch: "w-1", kind: "whole", value: ["a", "b", "c"] }]);
  });

  it("comes whole again when the error came after its reach moved", async () => {
    const all = core();
    const one = opened();
    await begun(one);
    all.push("b");
    let fails = () => {};
    one.call.mockImplementationOnce(
      () =>
        new Promise((_, refuse) => {
          fails = () => refuse(new BridgeRefusal("failed"));
        }),
    );
    move();
    await vi.advanceTimersByTimeAsync(300);
    move("reach", "acme");
    await vi.advanceTimersByTimeAsync(300);
    expect(one.call).toHaveBeenCalledTimes(2);
    fails();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(one.told().slice(2)).toEqual([{ watch: "w-1", kind: "whole", value: ["a", "b"] }]);
  });

  it("comes whole again when the error came while it was being read again", async () => {
    const all = core();
    const one = opened();
    await begun(one);
    all.push("b");
    let fails = () => {};
    one.call.mockImplementationOnce(
      () =>
        new Promise((_, refuse) => {
          fails = () => refuse(new BridgeRefusal("failed"));
        }),
    );
    move();
    await vi.advanceTimersByTimeAsync(300);
    let reads = () => {};
    watched.mockImplementationOnce(
      () =>
        new Promise((done) => {
          reads = () => done(more(["c"]));
        }),
    );
    all.push("c");
    move("reach", "acme");
    await vi.advanceTimersByTimeAsync(300);
    fails();
    await vi.advanceTimersByTimeAsync(1);
    reads();
    await vi.advanceTimersByTimeAsync(3_000);
    expect(one.told().slice(2)).toEqual([{ watch: "w-1", kind: "whole", value: ["a", "b", "c"] }]);
  });

  const slow = (one: ReturnType<typeof opened>) => {
    const late: ((why?: BridgeRefusal) => void)[] = [];
    one.call.mockImplementation(async (...said) => {
      late.push(said[3] as (why?: BridgeRefusal) => void);
      throw new BridgeRefusal("timeout");
    });
    return (why?: BridgeRefusal) => late.pop()?.(why);
  };

  it("comes whole again when the error came once its time had run out", async () => {
    const all = core();
    const one = opened();
    await begun(one);
    const fails = slow(one);
    all.push("b");
    move();
    await vi.advanceTimersByTimeAsync(300);
    fails(new BridgeRefusal("failed"));
    await vi.advanceTimersByTimeAsync(3_000);
    expect(one.told().slice(2)).toEqual([{ watch: "w-1", kind: "whole", value: ["a", "b"] }]);
  });

  it("comes whole again when the error came long after, and insists three times with that too", async () => {
    const all = core();
    const one = opened();
    await begun(one);
    const fails = slow(one);
    all.push("b");
    move();
    for (let times = 0; times < 6; times += 1) {
      await vi.advanceTimersByTimeAsync(60_000);
      fails(new BridgeRefusal("failed"));
    }
    await vi.advanceTimersByTimeAsync(60_000);
    expect(one.told().slice(2)).toEqual(
      Array.from({ length: 3 }, () => ({ watch: "w-1", kind: "whole", value: ["a", "b"] })),
    );
  });

  it("insists again with a page that failed three times and then answered well, however late", async () => {
    const one = opened();
    await begun(one);
    watched.mockImplementation(async () => whole(["b"]));
    for (let times = 0; times < 3; times += 1)
      one.call.mockRejectedValueOnce(new BridgeRefusal("failed"));
    const answered = slow(one);
    move();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(one.call).toHaveBeenCalledTimes(5);
    answered();
    one.call.mockRejectedValueOnce(new BridgeRefusal("failed")).mockResolvedValue(null);
    move();
    await vi.advanceTimersByTimeAsync(10_000);
    expect(one.call).toHaveBeenCalledTimes(7);
  });

  it("insists three times with a page that fails, and gives it the next change whole", async () => {
    const all = core();
    const one = opened();
    await begun(one);
    one.call.mockRejectedValue(new BridgeRefusal("failed"));
    all.push("b");
    move();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(one.call).toHaveBeenCalledTimes(5);
    await vi.advanceTimersByTimeAsync(600_000);
    expect(one.call).toHaveBeenCalledTimes(5);
    one.call.mockResolvedValue(null);
    all.push("c");
    move();
    await vi.advanceTimersByTimeAsync(300);
    expect(one.told().slice(5)).toEqual([{ watch: "w-1", kind: "whole", value: ["a", "b", "c"] }]);
  });

  it("insists three times too with a page that fails when told it is over", async () => {
    const one = opened();
    await begun(one);
    one.call.mockRejectedValue(new BridgeRefusal("failed"));
    watched.mockRejectedValue(refusal("denied"));
    move();
    await vi.advanceTimersByTimeAsync(600_000);
    expect(one.told().slice(1)).toEqual(
      Array.from({ length: 4 }, () => ({ watch: "w-1", kind: "over", value: null })),
    );
  });
});
