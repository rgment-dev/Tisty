import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  PLUGIN_API_NEXT: true,
}));
vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginHistoryReturns: vi.fn(),
  pluginLink: vi.fn(),
  pluginSees: vi.fn(),
}));
vi.mock("../api/app", () => ({ copied: vi.fn(), openLink: vi.fn() }));
vi.mock("../api/pluginKeeping", () => ({ pluginConfigure: vi.fn() }));

import type { OpenPlugin } from "../api/pluginOpened";
import { pluginCall, pluginHistoryReturns, pluginSees } from "../api/plugins";
import { type Hand, handOf, oneGesture } from "../plugins/kept/gesture";
import { setOpen } from "../plugins/kept/opened";
import {
  askedOf,
  OPEN_METHOD,
  opens,
  setOpener,
  setSectionOpener,
  setViewOpener,
  withinReach,
} from "../plugins/running/opening";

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

describe("ui.open with a page of the settings of Tisty", () => {
  const section = vi.fn();
  beforeEach(() => {
    section.mockReset();
    setSectionOpener(section);
  });
  afterEach(() => setSectionOpener(null));

  it.each(["agents", "window", "notices", "writing", "storage"])(
    "opens %s after a press",
    async (at) => {
      const asked = { kind: "settings", section: at };
      await expect(run(asked, oneGesture())).resolves.toBeNull();
      expect(section).not.toHaveBeenCalled();
      await expect(run(asked)).resolves.toBeNull();
      expect(section).toHaveBeenCalledExactlyOnceWith(at);
    },
  );

  it.each(["security", "sync", "copies", "plugins", "about", "health", "summary"])(
    "never opens %s",
    async (at) => {
      await expect(run({ kind: "settings", section: at })).rejects.toMatchObject({
        code: "invalid",
      });
      expect(section).not.toHaveBeenCalled();
    },
  );

  it("knows only that of the agents for a plugin made for 1.0, as it did then", async () => {
    setOpen([plugin("viewer", ["main"], ["ui.open"], false)]);
    const later = { kind: "settings", section: "window" };
    await expect(run(later)).rejects.toMatchObject({ code: "invalid" });
    expect(section).not.toHaveBeenCalled();
    await run({ kind: "settings", section: "agents" });
    expect(section).toHaveBeenCalledExactlyOnceWith("agents");
  });
});

describe("the folder a command is run under", () => {
  const recipes = {
    id: "F1",
    name: "Recipes",
    parent: null,
    icon: null,
    color: "teal",
    shown: true,
  };
  const answers = (all: Record<string, unknown>) =>
    vi.mocked(pluginCall).mockImplementation(async (_, method) => {
      if (method in all) return all[method];
      throw { code: 1, message: "denied" };
    });
  const listed = { items: [recipes], next: null };
  beforeEach(() => {
    vi.mocked(pluginCall).mockReset();
    vi.mocked(pluginSees)
      .mockReset()
      .mockResolvedValue({ locked: false, archived: false, by: { viewer: null } });
  });

  it("is told as the plugin's own list tells it, of a folder or of what holds a document", async () => {
    answers({ "docs.get": { id: "D", folder: "F1" }, "docs.listFolders": listed });
    expect(await withinReach("viewer", { command: "c", folder: "F1" })).toEqual({
      command: "c",
      folder: "F1",
      under: recipes,
    });
    expect(await withinReach("viewer", { command: "c", doc: "D" })).toEqual({
      command: "c",
      doc: "D",
      under: recipes,
    });
  });

  it("is left out when the list does not name it, cannot be read, or there is none", async () => {
    answers({ "docs.get": { id: "D", folder: "F9" }, "docs.listFolders": listed });
    expect(await withinReach("viewer", { command: "c", doc: "D" })).toEqual({
      command: "c",
      doc: "D",
    });
    answers({ "docs.get": { id: "D", folder: "F1" } });
    expect(await withinReach("viewer", { command: "c", doc: "D" })).toEqual({
      command: "c",
      doc: "D",
    });
    answers({ "docs.get": { id: "D", folder: null }, "docs.listFolders": listed });
    expect(await withinReach("viewer", { command: "c", doc: "D" })).toEqual({
      command: "c",
      doc: "D",
    });
    answers({ "docs.listFolders": listed });
    expect(await withinReach("viewer", { command: "c", doc: "D" })).toEqual({ command: "c" });
  });

  it("is never told to a plugin made for 1.0", async () => {
    setOpen([plugin("viewer", ["main"], ["ui.open"], false)]);
    answers({ "docs.get": { id: "D", folder: "F1" }, "docs.listFolders": listed });
    expect(await withinReach("viewer", { command: "c", doc: "D" })).toEqual({
      command: "c",
      doc: "D",
    });
    expect(pluginCall).toHaveBeenCalledExactlyOnceWith("viewer", "docs.get", { id: "D" });
  });
});

describe("ui.open with the earlier versions of a document", () => {
  const history = { kind: "history", id: "d1" };
  const shown = vi.fn();
  const holding = (...granted: string[]) => setOpen([plugin("viewer", [], granted)]);

  beforeEach(() => {
    shown.mockReset();
    vi.mocked(pluginCall).mockReset().mockRejectedValue({ code: 8, message: "denied" });
    vi.mocked(pluginHistoryReturns).mockReset().mockResolvedValue(true);
    setOpener(({ kind, id }) => ({ read: ["docs.get", id], open: () => shown(kind, id) }));
  });
  afterEach(() => setOpener(null));

  it("opens them with history.restore alone, and tells the plugin nothing", async () => {
    holding("history.restore");

    await expect(run(history)).resolves.toBeNull();

    expect(shown).toHaveBeenCalledExactlyOnceWith("history", "d1");
    expect(pluginHistoryReturns).toHaveBeenCalledExactlyOnceWith("viewer", "d1");
    expect(pluginCall).not.toHaveBeenCalled();
  });

  it.each([
    ["out of reach", () => Promise.resolve(false)],
    ["not to be asked about", () => Promise.reject(new Error("closed"))],
  ])("answers the same and opens nothing for one %s", async (_, says) => {
    holding("history.restore");
    vi.mocked(pluginHistoryReturns).mockImplementation(says);

    await expect(run(history)).resolves.toBeNull();

    expect(shown).not.toHaveBeenCalled();
  });

  it("opens nothing without a press", async () => {
    holding("history.restore");

    await expect(run(history, oneGesture())).resolves.toBeNull();

    expect(shown).not.toHaveBeenCalled();
    expect(pluginHistoryReturns).not.toHaveBeenCalled();
  });

  it("opens those of what it cannot read only where it holds history.restore", async () => {
    holding("ui.open");
    await run(history);
    expect(shown).not.toHaveBeenCalled();
    expect(pluginHistoryReturns).not.toHaveBeenCalled();

    holding("ui.open", "history.restore");
    await run(history);
    expect(shown).toHaveBeenCalledOnce();
  });

  it.each([{ kind: "doc", id: "d1" }, { kind: "file", id: "f1" }, { kind: "settings" }])(
    "refuses %j to who holds history.restore alone",
    async (args) => {
      holding("history.restore");

      await expect(run(args)).rejects.toMatchObject({
        code: "denied",
        data: { lacks: { permission: "ui.open" } },
      });

      expect(shown).not.toHaveBeenCalled();
    },
  );

  it("comes in at the door with either permission", () => {
    expect(opens("viewer", () => true, pressed())[OPEN_METHOD]).toMatchObject({
      permission: "ui.open",
      beside: ["history.restore"],
    });
  });
});
