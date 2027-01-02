import { act, cleanup, render, renderHook, screen, waitFor } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { Papers } from "../core";

interface Made {
  readonly plugin: { id: string; page: string; entry?: string; folder: () => unknown };
  readonly frame: HTMLIFrameElement;
  readonly call: ReturnType<typeof vi.fn>;
  readonly stop: ReturnType<typeof vi.fn>;
  readonly methods: Record<string, { run: (args: unknown) => Promise<unknown> }>;
  loaded: boolean;
  heard: boolean;
  fails(): void;
}
const made = vi.hoisted(() => [] as Made[]);
const rust = vi.hoisted(() => ({ ways: [] as unknown[] }));
const focused = vi.hoisted(() => new Set<() => void>());

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string) => (cmd === "plugin_sheet_ways" ? rust.ways : null),
}));
vi.mock("../api/events", async (real) => ({
  ...(await real<typeof import("../api/events")>()),
  onFocused: async (then: () => void) => {
    focused.add(then);
    return () => void focused.delete(then);
  },
}));
vi.mock("../plugins/running/frame", async (original) => ({
  ...(await original<typeof import("../plugins/running/frame")>()),
  mountPlugin: vi.fn((into: HTMLElement, plugin: Made["plugin"], wiring) => {
    const frame = document.createElement("iframe");
    into.append(frame);
    const one: Made = {
      plugin,
      frame,
      call: vi.fn().mockResolvedValue(null),
      stop: vi.fn(() => frame.remove()),
      methods: wiring.methods,
      loaded: false,
      heard: false,
      fails: () => wiring.onStopped("threw"),
    };
    made.push(one);
    return {
      frame,
      bridge: {
        call: one.call,
        stopped: false,
        get heard() {
          return one.heard;
        },
      },
      get loaded() {
        return one.loaded;
      },
      stop: one.stop,
    };
  }),
}));

import { AGENTS_CHANGED, AGENTS_ICON, agentsIcon, folderShown } from "../agentsSync";
import { askedOf, opens } from "../plugins/door/opening";
import {
  declaresPage,
  folderHides,
  folderLook,
  openAsked,
  openPage,
  setPageOpener,
  takeOpen,
  usePapersKept,
} from "../plugins/kept/folders";
import { spokenAs } from "../plugins/kept/offered";
import { setOpen } from "../plugins/kept/opened";
import { BridgeRefusal } from "../plugins/kept/refusal";
import { seeWays } from "../plugins/kept/sheets";
import FolderPage from "../plugins/running/FolderPage";

const TREE = {
  id: "agents",
  root: "agents",
  folder: { title: "Helpers", icon: "star", hue: "teal" },
  page: "folder.html",
  opens: ["new-skill"],
  hides: ["new-doc"],
} as const;
const plugin = (id: string, more: Partial<OpenPlugin> = {}, tree: object = TREE): OpenPlugin =>
  ({
    id,
    name: id,
    print: "1",
    provenance: "listed",
    granted: ["ui.trees", "ui.open"],
    contributes: { commands: [], views: [], bars: [], blocks: [], trees: [tree] },
    ...more,
  }) as unknown as OpenPlugin;

const ROOT = { id: "root", name: "AGENTS", icon: "robot", parent: null };
const onMade = vi.fn();
const page = (folder: string | null = "root") => (
  <FolderPage root="agents" folder={folder} otherwise={<p>common</p>} onMade={onMade} />
);
const last = () => made[made.length - 1];
const loads = () => {
  const said = last().plugin.folder();
  last().loaded = true;
  act(() => void last().frame.dispatchEvent(new Event("load")));
  return said;
};
const kept = async (id: string | null, plugins: OpenPlugin[]) => {
  rust.ways = [
    { kind: "folder:agents", plugin: id ?? undefined, plain: false, others: [], fresh: [] },
  ];
  await act(async () => {
    setOpen(plugins);
    await seeWays(plugins);
  });
};
const told = () => last().call.mock.calls.filter(([method]) => method === "folder.changed");

const lately = () => told().slice(-1)[0]?.[1];

beforeEach(() => {
  made.length = 0;
  onMade.mockClear();
});
afterEach(async () => {
  cleanup();
  setPageOpener(null);
  takeOpen("agents");
  await kept(null, []);
});

describe("the page of a folder", () => {
  it("gives the papers anew when what is declared of the folder changes, and only then", async () => {
    const papers = { folders: [ROOT], docs: [] } as unknown as Papers;
    const { result, rerender } = renderHook((now: Papers) => usePapersKept(now), {
      initialProps: papers,
    });
    expect(result.current).toBe(papers);
    await kept("alfa", [plugin("alfa")]);
    const named = result.current;
    expect(named.folders[0]).not.toBe(papers.folders[0]);
    expect(named).toStrictEqual(papers);
    rerender(papers);
    expect(result.current).toBe(named);
    const written = { ...papers, docs: [] };
    rerender(written);
    expect(result.current).not.toBe(named);
    expect(result.current.folders).toBe(named.folders);
    await kept("beta", [plugin("beta")]);
    expect(result.current).not.toBe(named);
  });

  it("stands once it is known who keeps the folder, though it was drawn before", async () => {
    const plugins = [plugin("alfa")];
    await act(async () => setOpen(plugins));
    render(page());
    expect(screen.getByText("common")).toBeTruthy();
    await kept("alfa", plugins);
    expect(last().plugin.id).toBe("alfa");
    expect(screen.queryByText("common")).toBeNull();
  });

  it("is of the plugin that keeps the folder, whoever made it, and of no other", async () => {
    await kept("beta", [plugin("alfa"), plugin("beta")]);
    render(page());
    expect(last().plugin).toMatchObject({ id: "beta", page: "folder", entry: "folder.html" });
    expect(screen.getByRole("region", { name: "Helpers" })).toBeTruthy();
    expect(document.querySelector("[data-view-by]")?.textContent).toContain("beta");
  });

  it("is the folder as any other with nobody to keep it, or a keeper with no page", async () => {
    await kept(null, [plugin("alfa")]);
    const { rerender } = render(page());
    expect(screen.getByText("common")).toBeTruthy();
    const { page: _none, opens: _nor, ...bare } = TREE;
    await kept("alfa", [plugin("alfa", {}, bare)]);
    rerender(page());
    expect(screen.getByText("common")).toBeTruthy();
    expect(made).toHaveLength(0);
  });

  it("gives way to the folder as any other when it fails, and the menus are whole again", async () => {
    await kept("alfa", [plugin("alfa")]);
    render(page());
    loads();
    expect(folderHides("agents")).toStrictEqual(["new-doc"]);
    act(() => last().fails());
    expect(screen.getByText("common")).toBeTruthy();
    expect(folderHides("agents")).toStrictEqual([]);

    await kept("alfa", [plugin("alfa", { print: "2" })]);
    expect(screen.queryByText("common")).toBeNull();
    expect(folderHides("agents")).toStrictEqual(["new-doc"]);
  });

  it("is told when something of the folder changes, and once it is made", async () => {
    await kept("alfa", [plugin("alfa")]);
    const { rerender } = render(page(null));
    expect(loads()).toStrictEqual({ folder: null, open: null });
    expect(onMade).not.toHaveBeenCalled();

    act(() => void window.dispatchEvent(new Event(AGENTS_CHANGED)));
    act(() => {
      for (const one of focused) one();
    });
    expect(told()).toHaveLength(2);

    rerender(page("root"));
    expect(lately()).toStrictEqual({ folder: "root", open: null });
    expect(onMade).toHaveBeenCalledWith("root");
    expect(made).toHaveLength(1);
  });

  it("is told nothing apart before it is there: the hello says it all", async () => {
    await kept("alfa", [plugin("alfa")]);
    render(page());
    act(() => void window.dispatchEvent(new Event(AGENTS_CHANGED)));
    expect(told()).toHaveLength(0);
  });
});

describe("opening the page at something", () => {
  it("comes once with the hello, and the next word of the folder says nothing to open", async () => {
    await kept("alfa", [plugin("alfa")]);
    setPageOpener(vi.fn());
    openPage("alfa", "new-skill");
    render(page());
    expect(openAsked("agents")).toBe("new-skill");
    expect(loads()).toStrictEqual({ folder: "root", open: "new-skill" });
    act(() => void window.dispatchEvent(new Event(AGENTS_CHANGED)));
    expect(lately()).toStrictEqual({ folder: "root", open: null });
  });

  it("comes at once to a page that is there, and again when it is asked again", async () => {
    await kept("alfa", [plugin("alfa")]);
    setPageOpener(vi.fn());
    render(page());
    loads();
    act(() => openPage("alfa", "new-skill"));
    act(() => openPage("alfa", "new-skill"));
    expect(told().map(([, said]) => said)).toStrictEqual([
      { folder: "root", open: "new-skill" },
      { folder: "root", open: "new-skill" },
    ]);
  });

  it("comes in one word with the folder that is made as it opens", async () => {
    await kept("alfa", [plugin("alfa")]);
    setPageOpener(vi.fn());
    const { rerender } = render(page(null));
    loads();
    act(() => {
      openPage("alfa", "new-skill");
      rerender(page("root"));
    });
    expect(told().map(([, said]) => said)).toStrictEqual([{ folder: "root", open: "new-skill" }]);
  });

  it("outlives a page made anew before it was there", async () => {
    await kept("alfa", [plugin("alfa")]);
    setPageOpener(vi.fn());
    openPage("alfa", "new-skill");
    render(page());
    await kept("alfa", [plugin("alfa", { granted: ["ui.trees", "ui.open", "docs.read"] })]);
    expect(made).toHaveLength(2);
    expect(loads()).toMatchObject({ open: "new-skill" });
  });

  it("is let go with the page it was for", async () => {
    await kept("alfa", [plugin("alfa")]);
    setPageOpener(vi.fn());
    openPage("alfa", "new-skill");
    render(page()).unmount();
    await waitFor(() => expect(openAsked("agents")).toBeNull());
  });

  it("is kept through the second mount of a development build", async () => {
    await kept("alfa", [plugin("alfa")]);
    setPageOpener(vi.fn());
    openPage("alfa", "new-skill");
    render(<StrictMode>{page()}</StrictMode>);
    await act(async () => undefined);
    expect(loads()).toMatchObject({ open: "new-skill" });
  });

  it("gives way too when its code breaks as it starts and it never answers", async () => {
    await kept("alfa", [plugin("alfa")]);
    render(page());
    last().call.mockRejectedValue(new BridgeRefusal("timeout"));
    loads();
    await waitFor(() => expect(screen.getByText("common")).toBeTruthy());
    expect(folderHides("agents")).toStrictEqual([]);
  });

  const empty = () => new BridgeRefusal("failed", { theirs: { message: "failed" } });

  it("gives way when it says as it loads that its code left it empty", async () => {
    await kept("alfa", [plugin("alfa")]);
    render(page());
    last().call.mockRejectedValue(empty());
    last().heard = true;
    loads();
    await waitFor(() => expect(screen.getByText("common")).toBeTruthy());
    expect(folderHides("agents")).toStrictEqual([]);
  });

  it("gives way when its code breaks after what it read, with nothing drawn", async () => {
    await kept("alfa", [plugin("alfa")]);
    render(page());
    last().heard = true;
    last().call.mockResolvedValueOnce(null).mockRejectedValue(empty());
    loads();
    await waitFor(() => expect(screen.getByText("common")).toBeTruthy());
    expect(last().call).toHaveBeenCalledTimes(2);
    expect(folderHides("agents")).toStrictEqual([]);
  });

  it("gives way at the last look when its code breaks late", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      await kept("alfa", [plugin("alfa")]);
      render(page());
      last().heard = true;
      loads();
      await act(() => vi.advanceTimersByTimeAsync(1_000));
      expect(folderHides("agents")).toStrictEqual(["new-doc"]);
      last().call.mockRejectedValue(empty());
      await act(() => vi.advanceTimersByTimeAsync(10_000));
      expect(screen.getByText("common")).toBeTruthy();
      expect(folderHides("agents")).toStrictEqual([]);
    } finally {
      vi.useRealTimers();
    }
  });

  it.each([
    ["has not got the call", new BridgeRefusal("failed", { theirs: { message: "unknown" } })],
    ["is busy past its time", new BridgeRefusal("timeout")],
  ])("stands when it talks to Tisty and %s", async (_, why) => {
    await kept("alfa", [plugin("alfa")]);
    render(page());
    last().call.mockRejectedValue(why);
    last().heard = true;
    loads();
    await waitFor(() => expect(folderHides("agents")).toStrictEqual(["new-doc"]));
    expect(screen.queryByText("common")).toBeNull();
  });

  it("stands once it answers", async () => {
    await kept("alfa", [plugin("alfa")]);
    render(page());
    loads();
    await waitFor(() => expect(folderHides("agents")).toStrictEqual(["new-doc"]));
    expect(last().call).toHaveBeenCalledWith("ping", null, 10_000);
    expect(screen.queryByText("common")).toBeNull();
  });

  it("tries again the page that failed, instead of keeping it for another day", async () => {
    await kept("alfa", [plugin("alfa")]);
    setPageOpener(vi.fn());
    render(page());
    loads();
    act(() => last().fails());
    expect(screen.getByText("common")).toBeTruthy();
    act(() => openPage("alfa", "new-skill"));
    expect(screen.queryByText("common")).toBeNull();
    expect(made).toHaveLength(2);
    expect(loads()).toMatchObject({ open: "new-skill" });
    expect(openAsked("agents")).toBeNull();
  });

  it("moves nothing for a plugin that does not keep the folder", async () => {
    await kept("beta", [plugin("alfa"), plugin("beta")]);
    const moved = vi.fn();
    setPageOpener(moved);
    openPage("alfa", "new-skill");
    expect(moved).not.toHaveBeenCalled();
    expect(openAsked("agents")).toBeNull();
    openPage("beta");
    expect(moved).toHaveBeenCalledWith("agents");
  });
});

describe("ui.open with page", () => {
  const hand = {
    claim: async () => undefined,
    claimToAsk: async () => undefined,
    agreed: () => undefined,
    refused: () => undefined,
    press: async () => undefined,
  };
  const ask = (args: unknown, allowed = true) =>
    opens("alfa", () => allowed, hand)["ui.open"].run(args);

  it("reads what it is asked for", () => {
    expect(askedOf({ kind: "page" })).toStrictEqual({ kind: "page" });
    expect(askedOf({ kind: "page", id: "new-skill" })).toStrictEqual({
      kind: "page",
      id: "new-skill",
    });
    for (const id of ["", 1, null]) expect(askedOf({ kind: "page", id })).toBeUndefined();
    expect(askedOf({ kind: "page", inFolder: true })).toBeUndefined();
  });

  it("opens only what the manifest declares, and only while the plugin may", async () => {
    await kept("alfa", [plugin("alfa")]);
    const moved = vi.fn();
    setPageOpener(moved);
    expect(declaresPage("alfa", "new-hook")).toBe(false);
    await expect(ask({ kind: "page", id: "new-hook" })).rejects.toMatchObject({ code: "invalid" });
    await expect(ask({ kind: "page" }, false)).resolves.toBeNull();
    expect(moved).not.toHaveBeenCalled();
    await expect(ask({ kind: "page", id: "new-skill" })).resolves.toBeNull();
    expect(moved).toHaveBeenCalledTimes(1);
    expect(openAsked("agents")).toBe("new-skill");
  });
});

describe("how the folder looks", () => {
  it("is what its keeper says, and Tisty's own with nobody", async () => {
    await kept("alfa", [plugin("alfa")]);
    expect(folderShown(ROOT)).toBe("Helpers");
    expect(folderLook("agents").hue).toBe("teal");
    await kept(null, []);
    expect(folderShown(ROOT)).not.toBe("Helpers");
    expect(folderLook("agents").hue).toBeUndefined();
  });

  it("keeps Tisty's own of what it leaves out", async () => {
    await kept("alfa", [plugin("alfa", {}, { ...TREE, folder: { title: "Helpers" } })]);
    expect(folderShown(ROOT)).toBe("Helpers");
    expect(folderLook("agents").hue).toBeUndefined();
    expect(agentsIcon()).toBe(AGENTS_ICON);
  });

  it("goes by its name in the language of the person", () => {
    const said = spokenAs(
      plugin("alfa", { locales: { es: { trees: { agents: { folder: "Ayudantes" } } } } }),
      ["es", "en"],
    );
    expect(said.contributes.trees?.[0].folder).toMatchObject({ title: "Ayudantes", icon: "star" });
  });
});
