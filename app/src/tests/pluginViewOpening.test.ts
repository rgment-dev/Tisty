import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  PLUGIN_API_NEXT: true,
}));
vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginLink: vi.fn(),
  pluginSees: vi.fn(),
}));
vi.mock("../api/app", () => ({ copied: vi.fn(), openLink: vi.fn() }));
vi.mock("../api/pluginKeeping", () => ({ pluginConfigure: vi.fn() }));

import type { OpenPlugin } from "../api/pluginOpened";
import { type Hand, handOf, oneGesture } from "../plugins/gesture";
import { setOpen } from "../plugins/host";
import { askedOf, OPEN_METHOD, opens, setViewOpener } from "../plugins/opening";

const view = (id: string) => ({ id, title: id, icon: "puzzle", entry: "ui/view.html" });

const plugin = (
  id: string,
  views: string[],
  granted = ["ui.open", "ui.views"],
  next = true,
): OpenPlugin => ({
  id,
  name: id,
  contributes: { commands: [], views: views.map(view), bars: [], blocks: [] },
  granted,
  ...(next && { speaksNext: true }),
});

const viewed = vi.fn();
const pressed = () => handOf(() => true);

const run = (args: unknown, hand: Hand = pressed(), allowed = () => true) =>
  opens("viewer", allowed, hand)[OPEN_METHOD].run(args);

beforeEach(() => {
  viewed.mockReset();
  setViewOpener(viewed);
  setOpen([plugin("viewer", ["main"]), plugin("other", ["theirs"])]);
});
afterEach(() => {
  setViewOpener(null);
  setOpen(null);
});

describe("ui.open with one of its own views", () => {
  it("accepts a view with or without beside, which is false unless said", () => {
    expect(askedOf({ kind: "view", id: "main" })).toEqual({
      kind: "view",
      id: "main",
      beside: false,
    });
    expect(askedOf({ kind: "view", id: "main", beside: true })).toEqual({
      kind: "view",
      id: "main",
      beside: true,
    });
  });

  it.each([
    [{ kind: "view", id: "main" }, false],
    [{ kind: "view", id: "main", beside: false }, false],
    [{ kind: "view", id: "main", beside: true }, true],
  ])("opens it in front or beside as asked by %j and answers null", async (args, beside) => {
    await expect(run(args)).resolves.toBeNull();

    expect(viewed).toHaveBeenCalledExactlyOnceWith("viewer", "main", beside);
  });

  it.each([
    { kind: "view", id: "theirs" },
    { kind: "view", id: "missing" },
    { kind: "view" },
    { kind: "view", id: "" },
    { kind: "view", id: 7 },
    { kind: "view", id: "main", beside: "yes" },
    { kind: "view", id: "main", beside: 1 },
    { kind: "view", id: "main", beside: null },
    { kind: "view", id: "main", extra: true },
    { kind: "view", id: "main", inFolder: true },
    { kind: "task", id: "t1", beside: true },
    { kind: "doc", id: "d1", beside: false },
    { kind: "settings", beside: true },
    { kind: "page", beside: true },
  ])("refuses %j as invalid and opens nothing", async (args) => {
    await expect(run(args)).rejects.toMatchObject({ code: "invalid" });
    expect(viewed).not.toHaveBeenCalled();
  });

  it("opens nothing without a press in its frame and still answers null", async () => {
    const hand = oneGesture();

    await expect(run({ kind: "view", id: "main", beside: true }, hand)).resolves.toBeNull();

    expect(viewed).not.toHaveBeenCalled();
  });

  it("spends one press on one view", async () => {
    const hand = oneGesture();
    hand.made();

    await run({ kind: "view", id: "main" }, hand);
    await run({ kind: "view", id: "main" }, hand);

    expect(viewed).toHaveBeenCalledOnce();
  });

  it("opens nothing for a page that is gone and still answers null", async () => {
    await expect(run({ kind: "view", id: "main" }, pressed(), () => false)).resolves.toBeNull();
    expect(viewed).not.toHaveBeenCalled();
  });

  it.each([
    ["a view", { kind: "view", id: "main" }, ["ui.open", "ui.views"]],
    ["a view beside", { kind: "view", id: "main", beside: true }, ["ui.open", "ui.views"]],
    ["a view it may not show", { kind: "view", id: "main", beside: true }, ["ui.open"]],
  ])("refuses %s to a plugin made for 1.0, as invalid as it was then", async (_, args, granted) => {
    setOpen([plugin("viewer", ["main"], granted, false)]);

    await expect(run(args)).rejects.toMatchObject({ code: "invalid" });
    expect(viewed).not.toHaveBeenCalled();
  });

  it("is denied without the views permission, naming the one it lacks", async () => {
    setOpen([plugin("viewer", ["main"], ["ui.open"])]);

    await expect(run({ kind: "view", id: "main", beside: true })).rejects.toMatchObject({
      code: "denied",
      data: { lacks: { permission: "ui.views" } },
    });
    expect(viewed).not.toHaveBeenCalled();
  });
});
