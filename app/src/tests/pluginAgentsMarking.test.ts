import { beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));

import { AGENTS_CHANGED } from "../agentsSync";
import { pluginCall } from "../api/plugins";
import { MARK_METHOD, marksHooks } from "../plugins/calls/agents/agentsMarking";
import { type Hand, handOf, oneGesture } from "../plugins/kept/gesture";

const call = vi.mocked(pluginCall);
const plugin = {
  id: "acme",
  name: "Acme",
  provenance: "reviewed",
  granted: ["agents.hooks"],
} as unknown as OpenPlugin;

const ARGS = { id: "guard", on: true };
const DONE = { answer: "done" };
const heard = vi.fn();
window.addEventListener(AGENTS_CHANGED, heard);
beforeEach(() => {
  call.mockReset().mockResolvedValue(DONE);
  heard.mockReset();
});

const mark = (hand: Hand) => marksHooks(plugin, hand)[MARK_METHOD].run(ARGS);

describe("agents.setMeterMark", () => {
  it("is denied without a gesture of the person and never reaches Tisty", async () => {
    await expect(mark(handOf(() => false))).rejects.toMatchObject({ code: "denied" });
    expect(call).not.toHaveBeenCalled();
    expect(heard).not.toHaveBeenCalled();
  });

  it("passes the call on as it came and says the agents changed", async () => {
    await expect(mark(handOf(() => true))).resolves.toStrictEqual(DONE);
    expect(call).toHaveBeenCalledExactlyOnceWith("acme", MARK_METHOD, ARGS, "token");
    expect(heard).toHaveBeenCalledOnce();
  });

  it("lets one gesture allow one call only", async () => {
    const hand = oneGesture();
    hand.made();
    await expect(mark(hand)).resolves.toStrictEqual(DONE);
    await expect(mark(hand)).rejects.toMatchObject({ code: "denied" });
    expect(call).toHaveBeenCalledOnce();
  });

  it("says nothing changed when Tisty refuses", async () => {
    call.mockRejectedValue(new Error("missing"));
    await expect(mark(handOf(() => true))).rejects.toThrow();
    expect(heard).not.toHaveBeenCalled();
  });
});
