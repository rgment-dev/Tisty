import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const configure = vi.hoisted(() => vi.fn(async () => undefined));
vi.mock("../featureFlags", async (original) => ({
  ...(await original<typeof import("../featureFlags")>()),
  PLUGIN_API_NEXT: true,
}));
vi.mock("../api/pluginKeeping", () => ({ pluginConfigure: configure }));
vi.mock("../api/plugins", () => ({
  pluginAssistants: vi.fn(async () => null),
  pluginLacksOne: vi.fn(),
  pluginSaidNo: vi.fn(async () => undefined),
  pluginStanding: vi.fn(async () => null),
}));

import type { OpenPlugin } from "../api/pluginOpened";
import { pluginLacksOne, pluginSaidNo, pluginStanding } from "../api/plugins";
import { t } from "../locales";
import { oneGesture } from "../plugins/kept/gesture";
import { setOpen } from "../plugins/kept/opened";
import {
  asksPermissions,
  CHECK_METHOD,
  forgetRequests,
  REQUEST_METHOD,
} from "../plugins/permissions";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";

const one = vi.mocked(pluginLacksOne);
const diary = { method: "docs.update", reach: { kind: "diary" } };
const lacks = { by: "person", permission: "docs.write", ask: "now" } as const;
const which = { key: 'docs.write "diary"', id: "docs.write", reach: "diary" } as const;
const drawing = { permission: "ui.views", run: async () => null };

const wired = (hand = oneGesture()) =>
  asksPermissions("ideas", { methods: { "ui.setCount": drawing }, grants: new Map(), hand });

const open = (speaksNext: boolean) =>
  setOpen([{ id: "ideas", name: "Ideas", granted: [], speaksNext } as unknown as OpenPlugin]);

beforeEach(() => {
  open(true);
  forgetRequests();
  configure.mockClear();
  vi.mocked(pluginSaidNo).mockClear();
  one.mockReset();
  vi.mocked(pluginStanding).mockClear();
});
afterEach(() => {
  cleanup();
  setOpen(null);
});

describe("one permission of those asked for more than once", () => {
  it("is told apart, and the plugin hears only what lacks", async () => {
    one.mockResolvedValue({ lacks, which });
    expect(await wired()[CHECK_METHOD].run(diary)).toEqual({ lacks, assistants: null });
    expect(one).toHaveBeenCalledExactlyOnceWith("ideas", "docs.update", undefined, diary.reach);
    expect(pluginStanding).not.toHaveBeenCalled();
  });

  it("given, leaves the rest of what lacks to be looked at", async () => {
    one.mockResolvedValue(null);
    expect(await wired()[CHECK_METHOD].run(diary)).toEqual({ lacks: null, assistants: null });
    expect(pluginStanding).toHaveBeenCalledOnce();
  });

  it("goes with the permission of a method only the window knows", async () => {
    one.mockResolvedValue({ lacks, which: null });
    await wired()[CHECK_METHOD].run({ method: "ui.setCount", reach: {} });
    expect(one).toHaveBeenCalledWith("ideas", "ui.setCount", "ui.views", {});
  });

  it("carries the refusal of Rust", async () => {
    one.mockRejectedValue({ code: -32602, message: "invalid" });
    await expect(wired()[CHECK_METHOD].run(diary)).rejects.toMatchObject({ code: "invalid" });
  });

  it("is what the person reads, and the row of Settings they are taken to", async () => {
    render(<PluginAsking />);
    one.mockResolvedValue({ lacks, which });
    const hand = oneGesture();
    hand.made();
    const answered = wired(hand)[REQUEST_METHOD].run(diary);
    await screen.findByText(t("pluginCanDiaryWrite"));
    await act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
    await userEvent.click(screen.getByRole("button", { name: t("pluginNeedsGrantGo") }));
    await answered;
    expect(configure).toHaveBeenCalledExactlyOnceWith("ideas", which.key);
    expect(pluginSaidNo).not.toHaveBeenCalled();
  });

  it("said no to, is kept as a no and not asked for again, though it can be given another way", async () => {
    render(<PluginAsking />);
    one.mockResolvedValueOnce({ lacks, which });
    const refused = { ...lacks, ask: "settings" } as const;
    one.mockResolvedValue({ lacks: refused, which });
    const hand = oneGesture();
    hand.made();
    const answered = wired(hand)[REQUEST_METHOD].run(diary);
    await screen.findByRole("dialog");
    await act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
    await userEvent.click(screen.getByRole("button", { name: t("pluginTargetsNo") }));
    expect(await answered).toEqual({ lacks: refused, assistants: null });
    expect(pluginSaidNo).toHaveBeenCalledExactlyOnceWith("ideas", which.key);

    hand.made();
    expect(await wired(hand)[REQUEST_METHOD].run(diary)).toEqual({
      lacks: refused,
      assistants: null,
    });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("a plugin made for the first minor", () => {
  beforeEach(() => open(false));

  it.each([CHECK_METHOD, REQUEST_METHOD])("hears from %s only what lacks", async (method) => {
    expect(await wired()[method].run({ method: CHECK_METHOD })).toEqual({ lacks: null });
  });

  it("is refused the reach of a permission", async () => {
    await expect(wired()[CHECK_METHOD].run(diary)).rejects.toMatchObject({ code: "invalid" });
    expect(one).not.toHaveBeenCalled();
  });
});
