import { act, cleanup, render, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { FolderWay, FolderWays } from "../api/pluginFolders";
import type { OpenPlugin } from "../api/pluginOpened";

interface Made {
  readonly plugin: { id: string; page: string; entry?: string; folder: () => unknown };
}
const made = vi.hoisted(() => [] as Made[]);
const ipc = vi.hoisted(() => ({
  folders: null as unknown,
  trees: [] as unknown[],
  calls: [] as string[],
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string) => {
    ipc.calls.push(cmd);
    if (cmd === "plugin_folders") return ipc.folders;
    if (cmd === "plugin_trees") return ipc.trees;
    return null;
  },
}));
vi.mock("../api/events", async (real) => ({
  ...(await real<typeof import("../api/events")>()),
  onFocused: async () => () => undefined,
}));
vi.mock("../plugins/running/frame", async (original) => ({
  ...(await original<typeof import("../plugins/running/frame")>()),
  mountPlugin: vi.fn((into: HTMLElement, plugin: Made["plugin"]) => {
    const frame = document.createElement("iframe");
    into.append(frame);
    made.push({ plugin });
    const bridge = { call: vi.fn().mockResolvedValue(null), stopped: false, heard: false };
    return { frame, bridge, loaded: false, stop: () => frame.remove() };
  }),
}));

import {
  folderKept,
  openAsked,
  openPage,
  setPageOpener,
  takeOpen,
  toldAs,
  useGivenPage,
} from "../plugins/kept/folders";
import { seeFolderWays } from "../plugins/kept/folderWays";
import { setOpen } from "../plugins/kept/opened";
import FolderPage from "../plugins/running/FolderPage";

const plugin = (id: string, root = "chosen"): OpenPlugin =>
  ({
    id,
    name: id,
    print: "1",
    provenance: "listed",
    granted: ["ui.trees"],
    contributes: {
      commands: [],
      views: [],
      bars: [],
      blocks: [],
      trees: [{ id: "shelves", root, page: "folder.html", opens: ["new-one"] }],
    },
  }) as unknown as OpenPlugin;

const way = (folder: string, id: string | null, more: Partial<FolderWay> = {}): FolderWay => ({
  folder,
  name: folder,
  own: true,
  by: id === null ? undefined : { id, name: id, asleep: false },
  ...more,
});

const ways = (...chosen: FolderWay[]): FolderWays => ({ offered: [], chosen, free: [] });

const given = (...chosen: FolderWay[]) => {
  ipc.folders = ways(...chosen);
  return act(() => seeFolderWays());
};

beforeEach(() => {
  made.length = 0;
  ipc.calls = [];
  ipc.trees = [];
});

afterEach(async () => {
  cleanup();
  setPageOpener(null);
  takeOpen("f1");
  takeOpen("f2");
  await given();
  setOpen(null);
});

describe("who shows a folder the person gave", () => {
  const plugins = [plugin("alfa"), plugin("beta")];

  it("is the plugin the choice says", () => {
    expect(folderKept("f1", plugins, [], [way("f1", "beta")])?.plugin.id).toBe("beta");
  });

  it.each([
    ["asleep", [way("f1", "alfa", { by: { id: "alfa", name: "alfa", asleep: true } })]],
    ["chosen for nobody", [way("f1", null)]],
    ["not chosen", [way("f2", "alfa")]],
  ])("is nobody for a folder %s", (_what, chosen) => {
    expect(folderKept("f1", plugins, [], chosen)).toBeNull();
  });

  it("is nobody when the plugin declares nothing for a given folder", () => {
    expect(folderKept("f1", [plugin("alfa", "agents")], [], [way("f1", "alfa")])).toBeNull();
  });

  it("is told the id only when the plugin may read the folder, and Agents always", () => {
    expect(toldAs("f1", "f1", [way("f1", "alfa", { told: true })])).toBe("f1");
    expect(toldAs("f1", "f1", [way("f1", "alfa")])).toBeNull();
    expect(toldAs("agents", "root", [])).toBe("root");
  });
});

describe("the page of a folder the person gave", () => {
  it("does not open with one put away, which opens as any other", async () => {
    setOpen([plugin("alfa")]);
    await given(way("f1", "alfa"));
    const { result, rerender } = renderHook(({ away }) => useGivenPage({ id: "f1", away }), {
      initialProps: { away: false },
    });
    expect(result.current).toBe("f1");

    rerender({ away: true });

    expect(result.current).toBeNull();
  });

  it.each([
    ["its id when it may read it", true, "f1"],
    ["no id when it may not", false, null],
  ])("is that of its plugin, and is told %s", async (_what, told, said) => {
    setOpen([plugin("alfa"), plugin("beta")]);
    await given(way("f1", "beta", { told }));

    render(<FolderPage root="f1" folder="f1" otherwise={<p>common</p>} onMade={vi.fn()} />);

    expect(made).toHaveLength(1);
    expect(made[0].plugin).toMatchObject({ id: "beta", page: "folder", entry: "folder.html" });
    expect(made[0].plugin.folder()).toStrictEqual({ folder: said, open: null });
  });

  it("opens in the folder given to the plugin that asks, at what it asks", async () => {
    setOpen([plugin("alfa"), plugin("beta")]);
    await given(way("f1", "beta"), way("f2", "alfa"));
    const moved = vi.fn();
    setPageOpener(moved);

    openPage("alfa", "new-one");

    expect(moved.mock.calls).toEqual([["f2"]]);
    expect(openAsked("f2")).toBe("new-one");
    expect(openAsked("f1")).toBeNull();
  });

  it("does not open for a plugin whose folder another one shows", async () => {
    setOpen([plugin("alfa"), plugin("beta")]);
    await given(way("f1", "beta"));
    const moved = vi.fn();
    setPageOpener(moved);

    openPage("alfa", "new-one");

    expect(moved).not.toHaveBeenCalled();
    expect(openAsked("f1")).toBeNull();
  });
});

describe("telling the plugins that their folders are others", () => {
  let fresh: typeof import("../plugins/kept/folderWays");
  const teller = vi.fn();
  const seen = async (...chosen: FolderWay[]) => {
    ipc.folders = ways(...chosen);
    ipc.calls = [];
    teller.mockClear();
    await fresh.seeFolderWays();
    return teller.mock.calls.map(([id]) => id).sort();
  };
  const reads = () => ipc.calls.filter((one) => one === "plugin_trees").length;

  beforeEach(async () => {
    vi.resetModules();
    fresh = await import("../plugins/kept/folderWays");
    fresh.setFoldersTeller(teller);
  });
  afterEach(() => fresh.setFoldersTeller(null));

  it("tells nobody at the first read", async () => {
    expect(await seen(way("f1", "alfa"))).toEqual([]);
    expect(reads()).toBe(0);
  });

  it("tells each plugin involved once, and reads the rows again", async () => {
    await seen(way("f1", "alfa"), way("f2", "alfa"));

    expect(await seen(way("f1", "beta"), way("f2", "beta"))).toEqual(["alfa", "beta"]);
    expect(reads()).toBe(1);

    expect(await seen(way("f1", "beta"))).toEqual(["beta"]);
    expect(reads()).toBe(1);
  });

  it("tells the plugin when it starts or stops being told which folder it is", async () => {
    await seen(way("f1", "alfa"));

    expect(await seen(way("f1", "alfa", { told: true }))).toEqual(["alfa"]);
  });

  it("tells nobody when the answer is the same", async () => {
    await seen(way("f1", "alfa"));

    expect(await seen(way("f1", "alfa"))).toEqual([]);
    expect(reads()).toBe(0);
  });
});
