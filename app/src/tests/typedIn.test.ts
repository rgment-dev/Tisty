import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Method } from "../plugins/kept/method";
import { BridgeRefusal } from "../plugins/kept/refusal";
import type { Refusal } from "../plugins/kept/types";

const pluginCall = vi.hoisted(() => vi.fn());
vi.mock("../api/plugins", () => ({
  pluginCall,
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));

vi.mock("../plugins/kept/served", async (original) => ({
  ...(await original<typeof import("../plugins/kept/served")>()),
  DOORS: (await import("../plugins/kept/apiNext")).DOORS,
}));

import { reads } from "../plugins/door/methods";
import { oneGesture } from "../plugins/kept/gesture";
import { triesAgain, typedIn } from "../plugins/kept/hand";

const AT = { kind: "ideas", doc: "sheet" };
const ARGS = { id: "sheet", print: "p", text: "words" };

const sheet = () => {
  const gesture = oneGesture();
  const methods: Record<string, Method> = { ...reads("acme") };
  typedIn(methods, AT, gesture);
  const write = (name = "docs.update") => {
    const method = methods[name];
    return method.run(ARGS, undefined, undefined, method.hand?.(ARGS));
  };
  return { gesture, methods, write };
};
const hands = () => pluginCall.mock.calls.map((all) => all[4]);

beforeEach(() => {
  pluginCall.mockReset().mockResolvedValue({ id: "sheet", print: "q" });
});

describe("what a page of a sheet writes", () => {
  it("says the person was at it, once for each thing they pressed", async () => {
    const { gesture, write } = sheet();
    gesture.made();
    await write();
    await write("docs.updateEntry");
    gesture.made();
    await write("docs.addEntry");
    expect(hands()).toEqual([AT, undefined, AT]);
  });

  it("says it of the entries it takes out as well", async () => {
    const { gesture, write } = sheet();
    gesture.made();
    await write("docs.removeEntries");
    expect(hands()).toEqual([AT]);
  });

  it("gives back what stood behind one that wrote nothing", async () => {
    const { gesture, write } = sheet();
    pluginCall.mockRejectedValueOnce("changed");
    gesture.made();
    await expect(write()).rejects.toMatchObject({ code: "changed" });
    await write();
    await write();
    expect(hands()).toEqual([AT, AT, undefined]);
  });

  it.each<Refusal>(["missing", "unfit", "denied", "invalid", "failed"])(
    "does not give it back on %s, which the same write would meet again",
    async (code) => {
      const { gesture, write } = sheet();
      pluginCall.mockRejectedValueOnce(code);
      gesture.made();
      await expect(write()).rejects.toMatchObject({ code });
      await write();
      expect(hands()).toEqual([AT, undefined]);
    },
  );

  it("takes the hand as the call comes in, however long its turn takes", async () => {
    vi.useFakeTimers();
    try {
      const { gesture, methods } = sheet();
      gesture.made();
      const hand = methods["docs.update"].hand?.(ARGS);
      await vi.advanceTimersByTimeAsync(9_000);
      await methods["docs.update"].run(ARGS, undefined, undefined, hand);
      expect(hands()).toEqual([AT]);
    } finally {
      vi.useRealTimers();
    }
  });

  it("says nothing of it elsewhere, nor of what is no document", async () => {
    const { gesture, methods } = sheet();
    gesture.made();
    expect(methods["store.set"].hand).toBeUndefined();
    expect(reads("acme")["docs.update"].hand).toBeUndefined();
  });
});

describe("whether a write is to come again", () => {
  it("is so for a task only while Tisty is busy, and for typed words also when the document moved on", () => {
    const codes: Refusal[] = ["busy", "changed", "missing", "unfit", "full", "failed"];
    const again = (kind?: string) =>
      codes.filter((code) => triesAgain(new BridgeRefusal(code), kind));
    expect(again("pressed")).toEqual(["busy"]);
    expect(again("ideas")).toEqual(["busy", "changed"]);
    expect(triesAgain(new Error("busy"))).toBe(false);
  });
});
