import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const { call, gone, read, doors } = vi.hoisted(() => ({
  call: vi.fn(),
  read: vi.fn(async (..._: unknown[]) => undefined),
  gone: vi.fn(async (_: string) => undefined),
  doors: {
    "drafts.hold": { any: ["docs.write"], does: "writes" },
    "drafts.get": { any: ["docs.write"], does: "reads" },
    "drafts.save": { any: ["docs.write"], does: "writes" },
    "drafts.drop": { any: ["docs.write"], does: "writes" },
  },
}));
vi.mock("../api/plugins", async (real) => ({
  ...(await real<typeof import("../api/plugins")>()),
  pluginCall: call,
  pluginPageGone: gone,
  pluginPageRead: read,
  pluginCancel: vi.fn(async () => undefined),
}));
vi.mock("../plugins/kept/api", async (real) => ({
  ...(await real<typeof import("../plugins/kept/api")>()),
  DOORS: doors,
}));

import { holdsBlock, holdsWords } from "../plugins/calls/drafts/drafts";
import { openBridge } from "../plugins/door/bridge";
import { reads } from "../plugins/door/methods";
import { oneGesture } from "../plugins/kept/gesture";
import { typedIn } from "../plugins/kept/hand";
import type { Method } from "../plugins/kept/method";
import { BridgeRefusal } from "../plugins/kept/refusal";
import { mountPlugin } from "../plugins/running/frame";

const TO = { of: { doc: "d1" } };
const card = (draft: string, text: string, more = {}) => ({
  draft,
  text,
  to: { block: "open" },
  whenClosed: "save",
  ...more,
});
const grants = new Map([["docs.write", { permission: "docs.write" }]]);
const pageOf = (nth: number) => call.mock.calls[nth][5];

const later = () => {
  let done: (value: unknown) => void = () => undefined;
  const work = new Promise((answer) => {
    done = answer;
  });
  return { work, done };
};

beforeEach(() => {
  call.mockReset().mockResolvedValue(card("a", "one"));
  gone.mockClear();
  read.mockClear();
});
afterEach(() => document.body.replaceChildren());

describe("the words a page holds", () => {
  it("say which page each call is of, the same for all and another for the next page", async () => {
    const one = holdsWords("acme", { methods: reads("acme") });
    const other = holdsWords("acme", { methods: reads("acme") });
    await one.methods["drafts.get"].run({});
    await one.methods["drafts.hold"].run({ to: TO, text: "one" });
    await other.methods["drafts.hold"].run({ to: TO, text: "one" });

    expect(Object.keys(one.methods).sort()).toEqual(
      ["docs.get", "docs.listEntries", ...Object.keys(doors)].sort(),
    );
    expect(pageOf(0)).toMatch(/^[0-9a-f]{32}$/);
    expect(pageOf(1)).toBe(pageOf(0));
    expect(pageOf(2)).not.toBe(pageOf(0));
  });

  it("are told gone once all the page asked is answered, and only if it asked anything", async () => {
    const idle = holdsWords("acme", { methods: reads("acme") });
    await idle.stop();
    expect(gone).not.toHaveBeenCalled();

    const page = holdsWords("acme", { methods: reads("acme") });
    const [first, lined] = [later(), later()];
    call.mockReturnValueOnce(first.work);
    const held = page.methods["drafts.hold"].run({ to: TO, text: "one" });
    page.lined(lined.work, "drafts.hold");
    const stopped = page.stop();
    first.done(card("a", "one"));
    await held;
    await new Promise((done) => setTimeout(done, 5));
    expect(gone).not.toHaveBeenCalled();
    lined.done(null);
    await stopped;

    expect(gone).toHaveBeenCalledExactlyOnceWith(pageOf(0));
  });

  it("are held before the page is told gone, though it closed right after asking", async () => {
    const into = document.createElement("div");
    document.body.append(into);
    const ports: MessagePort[] = [];
    const channel = globalThis.MessageChannel;
    vi.stubGlobal(
      "MessageChannel",
      class extends channel {
        constructor() {
          super();
          ports.push(this.port2);
        }
      },
    );
    const order: string[] = [];
    call.mockImplementation(async (_, name) => {
      order.push(name);
      return card("a", "one");
    });
    gone.mockImplementation(async () => {
      order.push("gone");
      return undefined;
    });
    const lined = vi.fn();
    const methods = reads("acme");
    const frame = mountPlugin(
      into,
      { id: "acme", page: "sheet" },
      { methods, grants, onLined: lined },
    );
    vi.unstubAllGlobals();
    const asks = (id: number, method: string, params: object) =>
      ports[0].postMessage(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    asks(1, "drafts.hold", { to: TO, text: "one" });
    asks(2, "drafts.hold", { to: TO, text: "two" });
    await vi.waitFor(() => expect(lined).toHaveBeenCalledTimes(2));
    frame.stop();
    await Promise.all(lined.mock.calls.map(([work]) => work));

    expect(order).toEqual(["drafts.hold", "drafts.hold", "gone"]);
  });

  it("carry the hand of the person once for each thing they pressed in a sheet", async () => {
    const methods: Record<string, Method> = { ...reads("acme") };
    const gesture = oneGesture();
    const at = { kind: "acme/board", doc: "d1" };
    typedIn(methods, at, gesture);
    const page = holdsWords("acme", { methods });
    const hold = async (method: string) => {
      const { hand, run } = page.methods[method];
      await run({ to: TO, text: "one" }, undefined, undefined, hand?.({}));
    };
    const hands = () => call.mock.calls.map((all) => all[4]);
    await hold("drafts.hold");
    gesture.made();
    await hold("drafts.hold");
    await hold("drafts.hold");
    await hold("drafts.save");
    expect(hands()).toEqual([undefined, at, undefined, undefined]);

    gesture.made();
    call.mockRejectedValueOnce({ code: 2, message: "busy" });
    await expect(hold("drafts.hold")).rejects.toMatchObject({ code: "busy" });
    await hold("drafts.hold");
    expect(hands().slice(4)).toEqual([at, at]);
  });

  it("go on from what the page is given again, once it holds any", async () => {
    const doc = { id: "d1", print: "p", body: { text: "one" } };
    call.mockImplementation(async (_, name) => (name === "docs.get" ? doc : card("a", "one")));
    const page = holdsWords("acme", { methods: reads("acme") });
    const told = vi.fn(async () => null);
    const bridge = page.hearing({ call: told, stopped: false });
    await page.methods["docs.get"].run({ id: "d1" });
    expect(read).not.toHaveBeenCalled();
    await page.methods["drafts.hold"].run({ to: TO, text: "one" });
    await expect(page.methods["docs.get"].run({ id: "d1" })).resolves.toEqual(doc);
    await bridge.call("live.changed", { watch: "w", kind: "whole", value: doc }, 5);
    await bridge.call("live.changed", { watch: "w", kind: "whole", value: { items: [] } });
    told.mockRejectedValueOnce(new Error("busy"));
    const missed = { watch: "w", kind: "whole", value: { ...doc, print: "never heard" } };
    await expect(bridge.call("live.changed", missed)).rejects.toThrow("busy");
    const part = { ...doc, print: "q" };
    const cut = { ...part, body: { text: "on", cut: true } };
    for (const value of [cut, { ...part, next: "2" }])
      await bridge.call("live.changed", { watch: "w", kind: "whole", value });

    expect(read.mock.calls).toEqual([
      ["acme", pageOf(1), ["p"]],
      ["acme", pageOf(1), ["p"]],
    ]);
    expect(told).toHaveBeenCalledTimes(5);
    expect(told).toHaveBeenCalledWith("live.changed", expect.anything(), 5);
  });

  it("go on from the entries the page is given again, and not from the print of their list", async () => {
    const pieces = [{ entry: "e2", print: "piece" }];
    const cut = { entry: "e4", print: "part", text: { text: "on", cut: true } };
    const items = [
      { entry: "e1", print: "entry", pieces },
      { entry: "e3", print: "some", pieces: [...pieces, cut] },
    ];
    const list = { items, next: null, print: "whole" };
    call.mockImplementation(async (_, name) =>
      name === "docs.listEntries" ? list : card("a", "one"),
    );
    const page = holdsWords("acme", { methods: reads("acme") });
    await page.methods["drafts.hold"].run({ to: TO, text: "one" });
    await page.methods["docs.listEntries"].run({ id: "d1" });

    expect(read.mock.calls).toEqual([["acme", pageOf(0), ["entry", "piece", "piece"]]]);
  });

  it("reach the page as Rust refused them", async () => {
    call.mockRejectedValue({ code: 10, message: "unfit" });
    const page = holdsWords("acme", { methods: reads("acme") });
    const { port1, port2 } = new MessageChannel();
    const bridge = openBridge(port1, { methods: page.methods, grants });
    const said = await new Promise<{ error: { message: string } }>((done) => {
      port2.onmessage = ({ data }) => done(JSON.parse(data));
      const params = { to: TO, text: "one" };
      port2.postMessage(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "drafts.hold", params }));
    });
    bridge.stop();

    expect(said.error.message).toBe("unfit");
  });
});

describe("in the window of a block", () => {
  const block = () => {
    const holding = vi.fn(async (_: string | null) => undefined);
    const lacks = vi.fn();
    const landed = vi.fn();
    return { holding, lacks, landed, ...holdsBlock({ holding, lacks, landed }) };
  };

  it("what is held is not saved yet, and only what waits for the person asks before closing", async () => {
    const { holding, lacks, onHeld } = block();
    await onHeld("drafts.hold", {}, card("a", "one"));
    expect(holding).not.toHaveBeenCalled();
    await onHeld("drafts.hold", {}, card("a", "two", { whenClosed: "ask" }));
    await onHeld("drafts.hold", {}, card("a", "three", { whenClosed: "keep" }));

    expect(holding.mock.calls).toEqual([["two"], [null]]);
    expect(lacks.mock.calls).toEqual([[true], [true], [true]]);
  });

  it("what went in is what the block says from then on, and what waits is not", async () => {
    const { holding, lacks, landed, onHeld } = block();
    await onHeld("drafts.hold", {}, card("a", "one", { whenClosed: "ask" }));
    await onHeld("drafts.save", { draft: "a" }, { answer: "waiting" });
    expect(landed).not.toHaveBeenCalled();
    expect(lacks).toHaveBeenLastCalledWith(true);
    await onHeld("drafts.save", { draft: "a" }, { answer: "done" });

    expect(landed).toHaveBeenCalledExactlyOnceWith("one");
    expect(holding.mock.calls).toEqual([["one"], [null]]);
    expect(lacks).toHaveBeenLastCalledWith(false);
  });

  it("what is let go of asks nothing more, and what is of another place tells nothing", async () => {
    const { holding, lacks, landed, onHeld } = block();
    await onHeld("drafts.hold", {}, card("b", "one", { to: TO, whenClosed: "ask" }));
    await onHeld("drafts.save", { draft: "b" }, { answer: "done" });
    expect(holding).not.toHaveBeenCalled();
    expect(lacks).not.toHaveBeenCalled();
    await onHeld("drafts.hold", {}, card("a", "one", { whenClosed: "ask" }));
    await onHeld("drafts.drop", { draft: "a" }, { answer: "done" });

    expect(holding.mock.calls).toEqual([["one"], [null]]);
    expect(landed).not.toHaveBeenCalled();
    expect(lacks).toHaveBeenLastCalledWith(false);
  });

  it("what Tisty would not hold asks before closing, until it is held, let go of or in the block", async () => {
    const { holding, lacks, onHeld, onUnheld, wrote } = block();
    const refused = { to: { block: "open" }, text: "one" };
    await onUnheld("drafts.hold", refused);
    expect(holding.mock.calls).toEqual([["one"]]);
    expect(lacks).toHaveBeenLastCalledWith(true);
    await wrote("another");
    expect(holding).toHaveBeenCalledTimes(1);
    await wrote("one");
    expect(holding).toHaveBeenLastCalledWith(null);
    expect(lacks).toHaveBeenLastCalledWith(false);

    await onUnheld("drafts.hold", refused);
    await onHeld("drafts.hold", {}, card("a", "one"));
    expect(holding.mock.calls).toEqual([["one"], [null], ["one"], [null]]);

    await onUnheld("drafts.hold", { to: TO, text: "one" });
    await onUnheld("drafts.save", { draft: "a" });
    expect(holding).toHaveBeenCalledTimes(4);
  });

  it("asks no more about words it holds once they are in the block, and goes on about newer ones", async () => {
    const { holding, lacks, onHeld, wrote } = block();
    await onHeld("drafts.hold", {}, card("a", "one", { whenClosed: "ask" }));
    await wrote("one");
    expect(holding.mock.calls).toEqual([["one"], [null]]);
    expect(lacks).toHaveBeenLastCalledWith(false);

    await onHeld("drafts.hold", {}, card("a", "one, and more", { whenClosed: "ask" }));
    await wrote("one");
    expect(holding).toHaveBeenLastCalledWith("one, and more");
    expect(lacks).toHaveBeenLastCalledWith(true);
  });

  it("goes on asking about what it would not hold though an older draft is saved", async () => {
    const { holding, lacks, onHeld, onUnheld } = block();
    await onHeld("drafts.hold", {}, card("a", "one"));
    await onUnheld("drafts.hold", { to: { block: "open" }, text: "one, and more" });
    await onHeld("drafts.save", { draft: "a" }, { answer: "done" });
    expect(holding).toHaveBeenLastCalledWith("one, and more");
    expect(lacks).toHaveBeenLastCalledWith(true);

    await onHeld("drafts.hold", {}, card("a", "one"));
    await onUnheld("drafts.hold", { to: { block: "open" }, text: "one, and more" });
    await onHeld("drafts.drop", { draft: "a" }, { answer: "done" });
    expect(holding).toHaveBeenLastCalledWith(null);
    expect(lacks).toHaveBeenLastCalledWith(false);
  });

  it("says from the start whether anything waits for it, and nothing of a part it asked for", async () => {
    const { holding, lacks, onHeld, onUnheld } = block();
    await onHeld("drafts.get", {}, { items: [], next: null });
    await onHeld("drafts.get", { of: { doc: "d" } }, { items: [], next: null });
    await onHeld("drafts.get", {}, { items: [card("a", "one")], next: null });
    expect(lacks.mock.calls).toEqual([[false], [true]]);
    expect(holding).not.toHaveBeenCalled();
    await onUnheld("drafts.hold", { to: { block: "open" }, text: "one" });
    await onHeld("drafts.get", {}, { items: [], next: null });
    expect(lacks).toHaveBeenLastCalledWith(true);
  });

  it("one left from another time is saved or let go of like one held here", async () => {
    for (const [method, value] of [
      ["drafts.save", { answer: "done" }],
      ["drafts.drop", { answer: "done" }],
    ] as const) {
      const { holding, lacks, landed, onHeld } = block();
      await onHeld("drafts.get", {}, { items: [card("a", "one")], next: null });
      await onHeld(method, { draft: "a" }, value);
      expect(lacks.mock.calls).toEqual([[true], [false]]);
      expect(landed.mock.calls).toEqual(method === "drafts.save" ? [["one"]] : []);
      expect(holding).not.toHaveBeenCalled();
    }
  });

  it("hears that words were refused before the page does, and not once its page was stopped", async () => {
    const said: string[] = [];
    const onUnheld = async (method: string) => void said.push(method);
    const page = holdsWords("acme", { methods: reads("acme"), onUnheld });
    const args = { to: { block: "open" }, text: "one" };
    call.mockRejectedValueOnce({ code: 6, message: "full" });
    await expect(page.methods["drafts.hold"].run(args)).rejects.toMatchObject({ code: "full" });
    expect(said).toEqual(["drafts.hold"]);
    call.mockRejectedValueOnce({ code: 4, message: "stopped" });
    await expect(page.methods["drafts.hold"].run(args)).rejects.toMatchObject({ code: "stopped" });
    expect(said).toEqual(["drafts.hold"]);
  });
});

describe("what could not be held once its page was gone", () => {
  it("is told, unless Tisty still has it or it was held after", async () => {
    const { landed, unlanded } = await import("../plugins/running/unlanded");
    const kept = () => JSON.parse(localStorage.getItem("tisty.unlanded") ?? '{"all":[]}').all;
    const who = { id: "acme", name: "Acme" };
    const why = new BridgeRefusal("failed");
    unlanded(who, "drafts.save", { draft: "a" }, why);
    unlanded(who, "drafts.drop", { draft: "a" }, why);
    expect(kept()).toEqual([]);
    unlanded(who, "drafts.hold", { to: TO, text: "one" }, why);
    expect(kept()).toMatchObject([{ plugin: "acme", words: "one" }]);
    unlanded(who, "drafts.hold", { to: TO, text: "two", draft: "a" }, why);
    landed("acme", "drafts.hold", { to: TO, text: "three", draft: "a" });
    expect(kept()).toMatchObject([{ words: "one" }]);
  });
});
