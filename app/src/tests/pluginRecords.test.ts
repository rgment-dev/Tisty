import { beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));

import { pluginCall, pluginCancel } from "../api/plugins";
import { DEVICE_RECORD, device } from "../plugins/calls/device/device";
import { handOf } from "../plugins/kept/gesture";
import { PAGE_GONE } from "../plugins/kept/method";
import { forgetNoes, NOES_IN_A_ROW } from "../plugins/kept/noes";
import type { Settled } from "../plugins/kept/types";

const call = vi.mocked(pluginCall);
const cancel = vi.mocked(pluginCancel);
const plugin = { id: "voice", name: "Voice", granted: [DEVICE_RECORD], hears: [] };
const settled = (answer: Settled["answer"]): Settled => ({
  answer,
  things: answer === "done" ? [{ attached: "attachments/recording-1a2b3c4d.m4a" }] : [],
  print: null,
  review: null,
});

const records = (pressed = true, signal?: AbortSignal) =>
  device(
    plugin as unknown as OpenPlugin,
    handOf(() => pressed),
    () => true,
  )[DEVICE_RECORD].run({ kind: "sound" }, signal);

beforeEach(() => {
  vi.clearAllMocks();
  forgetNoes();
});

describe("a plugin that asks for a recording", () => {
  it("opens nothing when the person pressed nothing", async () => {
    await expect(records(false)).rejects.toMatchObject({ code: "denied" });
    expect(call).not.toHaveBeenCalled();
  });

  it("is told of the file the person accepted", async () => {
    call.mockResolvedValue(settled("done"));
    await expect(records()).resolves.toEqual(settled("done"));
    expect(call).toHaveBeenCalledWith("voice", DEVICE_RECORD, { kind: "sound" }, "token");
  });

  it("opens no more windows after so many noes in a row", async () => {
    call.mockResolvedValue(settled("declined"));
    for (let no = 0; no < NOES_IN_A_ROW; no += 1) await records();
    call.mockClear();
    await expect(records()).resolves.toEqual(settled("declined"));
    expect(call).not.toHaveBeenCalled();
  });

  it("has one window at a time", async () => {
    let ends = (_: Settled) => {};
    call.mockReturnValue(new Promise((done) => (ends = done)));
    const first = records();
    await expect(records()).rejects.toMatchObject({ code: "busy" });
    await vi.waitFor(() => expect(call).toHaveBeenCalledTimes(1));
    ends(settled("done"));
    await first;
  });

  it("ends when the page that asked for it goes", async () => {
    const page = new AbortController();
    call.mockReturnValue(new Promise(() => {}));
    void records(true, page.signal);
    await vi.waitFor(() => expect(call).toHaveBeenCalled());
    page.abort(PAGE_GONE);
    expect(cancel).toHaveBeenCalledWith("voice", "token");
  });
});
