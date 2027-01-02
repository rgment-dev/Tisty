import { act, cleanup, render, screen } from "@testing-library/react";
import type { PluginBarItem } from "tisty-api";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AGENTS_ICON, AGENTS_NAME, type AgentsAt, type AgentsState, agentsAt } from "../agentsSync";
import type { Contributes, OpenPlugin } from "../api/pluginOpened";
import type { ItemNow, Seen } from "../api/plugins";
import type { Folded } from "../core";
import {
  barChoices,
  dropWaiting,
  viewChoices,
  withBars,
} from "../plugins/calls/interface/pluginChoices";
import SidePluginViews from "../plugins/calls/interface/SidePluginViews";
import { countSaid, forgetItems, readItems, shownViewsOf } from "../plugins/kept/items";
import { setOpen, setRunner } from "../plugins/kept/opened";
import { SEEN_WITHIN_MS } from "../plugins/kept/soon";
import { markup } from "../ui/Glyph";
import type { Choice } from "../ui/Menu";

const rust = vi.hoisted(() => ({
  items: (): Promise<unknown> => Promise.resolve([]),
  forgot: [] as unknown[],
  sees: (_at: unknown, _id: unknown): Promise<unknown> => Promise.resolve(null),
  met: (_args: unknown): Promise<unknown> => Promise.resolve({}),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: { at?: string; id?: string }) => {
    if (cmd === "plugin_items") return rust.items();
    if (cmd === "plugin_items_forget") rust.forgot.push(args?.id);
    if (cmd === "plugin_sees") return rust.sees(args?.at, args?.id);
    if (cmd === "plugin_bars_met") return rust.met(args);
    return Promise.resolve(null);
  },
}));

const bar = (id: string, more: Partial<PluginBarItem> = {}): PluginBarItem => ({
  id,
  title: `Title ${id}`,
  where: "doc",
  command: "run",
  ...more,
});

const plugin = (id: string, more: Partial<Contributes> = {}): OpenPlugin => ({
  id,
  name: `Name ${id}`,
  contributes: {
    commands: [{ id: "run", title: "Run" }],
    views: [],
    bars: [],
    blocks: [],
    ...more,
  },
  granted: ["ui.commands", "ui.bars", "ui.views", "agents.read"],
});

const BOARD = { id: "main", title: "Board", icon: "kanban", entry: "board.html" };

const seen = (by: Seen["by"], more: Partial<Seen> = {}): Seen => ({
  locked: false,
  archived: false,
  by,
  ...more,
});

const said = (id: string, more: Partial<ItemNow>, kind: ItemNow["kind"] = "bar"): ItemNow => ({
  plugin: "alpha",
  kind,
  id,
  hidden: false,
  disabled: false,
  active: false,
  count: 0,
  ...more,
});

const say = (...items: ItemNow[]) => {
  rust.items = () => Promise.resolve(items);
  return act(() => readItems());
};

const failWith = vi.fn();
const runner = vi.fn(() => Promise.resolve(null));
const ids = (all: Choice[]) => all.map((one) => one.key.split(":")[2]);
const onDoc = (now: Seen) => barChoices("doc", now, { doc: "f-1" }, failWith);

beforeEach(async () => {
  failWith.mockReset();
  runner.mockClear();
  setRunner(runner);
  await say();
});

afterEach(() => {
  cleanup();
  setOpen(null);
  setRunner(null);
});

describe("the options of a plugin in a menu", () => {
  it("go under the name of their plugin with their own icon, or a puzzle piece", () => {
    setOpen([plugin("alpha", { bars: [bar("send", { icon: "network" }), bar("plain")] })]);
    const all = onDoc(seen({ alpha: "doc" }));
    expect(all.map((one) => [one.label, one.glyph, one.group])).toEqual([
      ["Title send", "network", "Name alpha"],
      ["Title plain", "puzzle", "Name alpha"],
    ]);
  });

  it("show only where the plugin may read what the menu opened on", () => {
    setOpen([plugin("alpha", { bars: [bar("a")] }), plugin("beta", { bars: [bar("b")] })]);
    expect(ids(onDoc(seen({ beta: "doc" })))).toEqual(["b"]);
    expect(onDoc(seen({}))).toEqual([]);
  });

  it("wait for the type, the lock and the archive they name", () => {
    setOpen([
      plugin("alpha", {
        bars: [
          bar("cards", { when: { kinds: ["alpha/card", "ideas"] } }),
          bar("open", { when: { locked: false } }),
          bar("shut", { when: { locked: true } }),
          bar("kept", { when: { archived: true } }),
          bar("both", { when: { kinds: ["doc"], archived: false } }),
          bar("always"),
        ],
      }),
    ]);
    expect(ids(onDoc(seen({ alpha: "doc" })))).toEqual(["open", "both", "always"]);
    expect(ids(onDoc(seen({ alpha: "alpha/card" })))).toEqual(["cards", "open", "always"]);
    expect(ids(onDoc(seen({ alpha: "doc" }, { locked: true, archived: true })))).toEqual([
      "shut",
      "kept",
      "always",
    ]);
  });

  it("wear what the plugin changed of them while it runs", async () => {
    setOpen([
      plugin("alpha", {
        bars: [bar("off", { reason: "No board is open" }), bar("gone"), bar("lit")],
      }),
    ]);
    await say(
      said("off", { disabled: true }),
      said("gone", { hidden: true }),
      said("lit", { active: true, count: 1200 }),
    );
    const [off, lit] = onDoc(seen({ alpha: "doc" }));
    expect(off).toMatchObject({ label: "Title off", hint: "No board is open" });
    off.onPick?.();
    expect(failWith).toHaveBeenCalledWith("No board is open");
    expect(runner).not.toHaveBeenCalled();
    expect(lit).toMatchObject({ label: "Title lit", on: true, mark: "999+" });
    lit.onPick?.();
    expect(runner).toHaveBeenCalledWith("alpha", { doc: "f-1", command: "run" });
  });

  it("on its own entry are those of that plugin alone, told which entry", () => {
    const mine = { views: [BOARD], bars: [bar("tidy", { where: "view" as const })] };
    setOpen([plugin("alpha", mine), plugin("beta", mine)]);
    const all = viewChoices("alpha", "main", failWith);
    expect(all.map((one) => one.key)).toEqual(["plugin:alpha:tidy"]);
    all[0].onPick?.();
    expect(runner).toHaveBeenCalledWith("alpha", { view: "main", command: "run" });
  });
});

describe("opening a menu plugins add to", () => {
  const open = vi.fn();
  beforeEach(() => open.mockReset());

  it("asks Rust nothing and opens at once when no plugin adds to it", () => {
    rust.sees = vi.fn();
    setOpen([plugin("alpha", { bars: [bar("a")] })]);
    withBars("folder", "F1", { folder: "F1" }, failWith, open);
    expect(open).toHaveBeenCalledWith([]);
    expect(rust.sees).not.toHaveBeenCalled();
  });

  it("opens with theirs once Rust says who may read it", async () => {
    rust.sees = vi.fn(() => Promise.resolve(seen({ alpha: null })));
    setOpen([plugin("alpha", { bars: [bar("a", { where: "folder" })] })]);
    withBars("folder", "F1", { folder: "F1" }, failWith, open);
    await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1));
    expect(rust.sees).toHaveBeenCalledWith("folder", "F1");
    expect(ids(open.mock.calls[0][0])).toEqual(["a"]);
  });

  describe("with one that waits for what the document says", () => {
    const waits = bar("send", { when: { filter: { fields: { state: "draft" } } } as never });
    const opened = async () => {
      rust.sees = () => Promise.resolve(seen({ alpha: "doc", beta: "doc" }));
      setOpen([plugin("alpha", { bars: [bar("a"), waits] }), plugin("beta", { bars: [bar("b")] })]);
      withBars("doc", "f-1", { doc: "f-1" }, failWith, open);
      await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1));
      return ids(open.mock.calls[0][0]);
    };

    it("shows it only where Rust says it goes, asked only of who has one", async () => {
      rust.met = vi.fn(() => Promise.resolve({ alpha: ["send"] }));
      expect(await opened()).toEqual(["a", "send", "b"]);
      expect(rust.met).toHaveBeenCalledWith({ at: "doc", id: "f-1", plugins: ["alpha"] });
    });

    it("leaves out that one alone where it does not go, or nobody can tell", async () => {
      rust.met = () => Promise.resolve({ alpha: [] });
      expect(await opened()).toEqual(["a", "b"]);
      open.mockReset();
      rust.met = () => Promise.reject(new Error("gone"));
      expect(await opened()).toEqual(["a", "b"]);
    });

    it("asks Rust for one that waits for how its mirror stands", async () => {
      rust.sees = () => Promise.resolve(seen({ alpha: "doc" }));
      rust.met = vi.fn(() => Promise.resolve({ alpha: ["resume"] }));
      const resume = bar("resume", { when: { mirror: "paused" } as never });
      setOpen([plugin("alpha", { bars: [resume] })]);
      withBars("doc", "f-1", { doc: "f-1" }, failWith, open);
      await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1));
      expect(rust.met).toHaveBeenCalledWith({ at: "doc", id: "f-1", plugins: ["alpha"] });
      expect(ids(open.mock.calls[0][0])).toEqual(["resume"]);
    });

    it("opens with the others when only that answer is late", async () => {
      vi.useFakeTimers();
      try {
        rust.met = () => new Promise(() => {});
        rust.sees = () => Promise.resolve(seen({ alpha: "doc", beta: "doc" }));
        setOpen([
          plugin("alpha", { bars: [bar("a"), waits] }),
          plugin("beta", { bars: [bar("b")] }),
        ]);
        withBars("doc", "f-1", { doc: "f-1" }, failWith, open);
        await vi.advanceTimersByTimeAsync(SEEN_WITHIN_MS);
        expect(open).toHaveBeenCalledTimes(1);
        expect(ids(open.mock.calls[0][0])).toEqual(["a", "b"]);
      } finally {
        vi.useRealTimers();
      }
    });
  });

  it("still opens, without theirs, when Rust does not answer for it", async () => {
    rust.sees = () => Promise.reject(new Error("gone"));
    setOpen([plugin("alpha", { bars: [bar("a")] })]);
    withBars("doc", "f-1", { doc: "f-1" }, failWith, open);
    await vi.waitFor(() => expect(open).toHaveBeenCalledWith([]));
  });

  it("opens without theirs when Rust is busy, and never twice", async () => {
    vi.useFakeTimers();
    try {
      let answer: (now: Seen) => void = () => {};
      rust.sees = () => new Promise((ready) => (answer = ready as (now: Seen) => void));
      setOpen([plugin("alpha", { bars: [bar("a")] })]);
      withBars("doc", "f-1", { doc: "f-1" }, failWith, open);
      await vi.advanceTimersByTimeAsync(SEEN_WITHIN_MS - 1);
      expect(open).not.toHaveBeenCalled();
      await vi.advanceTimersByTimeAsync(1);
      expect(open).toHaveBeenCalledWith([]);
      answer(seen({ alpha: "doc" }));
      await vi.runAllTimersAsync();
      expect(open).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("opens only the last one asked for", async () => {
    const answers: ((now: Seen) => void)[] = [];
    rust.sees = () => new Promise((ready) => answers.push(ready as (now: Seen) => void));
    setOpen([plugin("alpha", { bars: [bar("a")] })]);
    const first = vi.fn();
    withBars("doc", "f-1", { doc: "f-1" }, failWith, first);
    withBars("doc", "f-2", { doc: "f-2" }, failWith, open);
    answers[1](seen({ alpha: "doc" }));
    answers[0](seen({ alpha: "doc" }));
    await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1));
    expect(first).not.toHaveBeenCalled();
  });
});

describe("a menu opened while another waits", () => {
  it("is not replaced by the one that waited", async () => {
    setOpen([plugin("alpha", { bars: [bar("send")] })]);
    let answer = (_now: Seen) => {};
    rust.sees = () => new Promise<Seen>((ready) => (answer = ready));
    const open = vi.fn();
    withBars("doc", "f-1", { doc: "f-1" }, failWith, open);
    dropWaiting();
    await act(async () => answer(seen({ alpha: "doc" })));
    expect(open).not.toHaveBeenCalled();
  });
});

describe("the entry of a plugin in the sidebar", () => {
  it("shows its count and goes out of sight when the plugin says so", async () => {
    setOpen([plugin("alpha", { views: [BOARD] })]);
    render(<SidePluginViews chosen={{ named: "tasks" }} onChoose={() => {}} />);
    await say(said("main", { count: 3 }, "view"));
    expect(screen.getByRole("button").textContent?.trim()).toBe("Board3");
    expect(screen.getByTitle("Board · Name alpha · 3")).toBeTruthy();
    await say(said("main", { hidden: true }, "view"));
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("wears the line the plugin draws by itself", () => {
    setOpen([plugin("alpha", { views: [{ ...BOARD, icon: "path:M3 3h18v18" }] })]);
    render(<SidePluginViews chosen={{ named: "tasks" }} onChoose={() => {}} />);
    expect(screen.getByRole("button").querySelector('path[d="M3 3h18v18"]')).toBeTruthy();
  });

  it("says what its number means, and nothing of it without a number", async () => {
    setOpen([plugin("alpha", { views: [BOARD] })]);
    render(<SidePluginViews chosen={{ named: "tasks" }} onChoose={() => {}} />);
    await say(said("main", { count: 3, countLabel: "3 ideas wait" }, "view"));
    expect(screen.getByRole("button", { name: /^Board ?3 ideas wait$/ })).toBeTruthy();
    expect(screen.getByTitle("Board · Name alpha · 3 ideas wait")).toBeTruthy();

    await say(said("main", { countLabel: "3 ideas wait" }, "view"));
    expect(screen.getByRole("button").textContent?.trim()).toBe("Board");
    expect(screen.getByTitle("Board · Name alpha")).toBeTruthy();
  });

  it("leaves the palette with it", async () => {
    const all = [plugin("alpha", { views: [BOARD] })];
    expect(shownViewsOf(all)).toHaveLength(1);
    await say(said("main", { hidden: true }, "view"));
    expect(shownViewsOf(all)).toEqual([]);
  });

  it("keeps what it knew when Rust does not answer, and the last answer when two cross", async () => {
    await say(said("main", { hidden: true }, "view"));
    const all = [plugin("alpha", { views: [BOARD] })];
    rust.items = () => Promise.reject(new Error("gone"));
    await readItems();
    expect(shownViewsOf(all)).toEqual([]);

    let late: (items: ItemNow[]) => void = () => {};
    rust.items = () => new Promise((ready) => (late = ready));
    const old = readItems();
    rust.items = () => Promise.resolve([]);
    await readItems();
    late([said("main", { hidden: true }, "view")]);
    await old;
    expect(shownViewsOf(all)).toHaveLength(1);
  });
});

describe("a page that starts again", () => {
  it("leaves its entries as declared, in Rust and here", async () => {
    await say(said("main", { hidden: true }, "view"));
    rust.items = () => Promise.resolve([]);
    await forgetItems("alpha");
    expect(rust.forgot).toEqual(["alpha"]);
    expect(shownViewsOf([plugin("alpha", { views: [BOARD] })])).toHaveLength(1);
  });
});

describe("countSaid", () => {
  it("says nothing for none and stops at 999", () => {
    expect([undefined, 0, 1, 999, 1000].map(countSaid)).toEqual([
      undefined,
      undefined,
      "1",
      "999",
      "999+",
    ]);
  });
});

describe("the icons a plugin may ask for", () => {
  it.each(["pause", "refresh", "download"])("include %s, which the window draws", (icon) => {
    expect(markup(icon)).toBeTruthy();
  });
});

describe("the options of a plugin in a folder of Agents", () => {
  const PAUSE = bar("pause", {
    where: "folder",
    title: "Pause {name}",
    when: { agents: "assistant", syncs: true },
  });
  const all = [
    bar("root", { where: "folder", when: { agents: "root" } }),
    bar("start", { where: "folder", when: { agents: "root", syncs: false } }),
    PAUSE,
    bar("resume", { where: "folder", when: { agents: "assistant", syncs: false } }),
    bar("theirs", { where: "folder", when: { agents: "assistant" } }),
    bar("any", { where: "folder" }),
  ];
  const offered = (at: AgentsAt | null) => {
    setOpen([plugin("alpha", { bars: all })]);
    return barChoices("folder", seen({ alpha: null }), { folder: "F1" }, failWith, at);
  };
  const claude = (syncs: boolean | null): AgentsAt => ({
    at: "assistant",
    id: "claude",
    name: "Claude",
    syncs,
  });

  it("show those of the folder they name, and none of them outside Agents", () => {
    expect(ids(offered(null))).toEqual(["any"]);
    expect(ids(offered({ at: "root", syncs: true }))).toEqual(["root", "any"]);
    expect(ids(offered({ at: "root", syncs: false }))).toEqual(["root", "start", "any"]);
  });

  it("wait for the sync of the assistant, and offer neither while the whole folder is paused", () => {
    expect(ids(offered(claude(true)))).toEqual(["pause", "theirs", "any"]);
    expect(ids(offered(claude(false)))).toEqual(["resume", "theirs", "any"]);
    expect(ids(offered(claude(null)))).toEqual(["theirs", "any"]);
  });

  it("name the assistant and tell the command whose folder it was run on", () => {
    const [pause] = offered(claude(true));
    expect(pause.label).toBe("Pause Claude");
    pause.onPick?.();
    expect(JSON.stringify(runner.mock.calls)).toContain('"agent":"claude"');
  });

  it("tell no assistant to an option that names none", () => {
    const all = offered(claude(true));
    all[all.length - 1].onPick?.();
    expect(runner).toHaveBeenCalledOnce();
    expect(JSON.stringify(runner.mock.calls)).not.toContain('"agent"');
  });

  it("come with the menu that opens on the folder", async () => {
    rust.sees = () => Promise.resolve(seen({ alpha: null }));
    setOpen([plugin("alpha", { bars: [PAUSE] })]);
    const open = vi.fn();
    withBars("folder", "F1", { folder: "F1" }, failWith, open, claude(true));
    await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1));
    expect(open.mock.calls[0][0].map((one: Choice) => one.label)).toEqual(["Pause Claude"]);
  });
});

describe("the options of a plugin that name a folder or wait for a root one", () => {
  const KEEP = bar("keep", { where: "folder", title: "Keep {name}" });
  const ROOT = bar("root", { where: "folder", title: "Share {name}", when: { folder: "root" } });
  const named = async (name: string, bars = [KEEP]) => {
    rust.sees = () => Promise.resolve(seen({ alpha: null }));
    setOpen([plugin("alpha", { bars })]);
    const open = vi.fn();
    withBars("folder", "F1", { folder: "F1" }, failWith, open, null, name);
    await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1));
    return open.mock.calls[0][0] as Choice[];
  };

  it("say its name as it is and tell it to no plugin", async () => {
    const [keep] = await named("Work $& {name}");
    expect(keep.label).toBe("Keep Work $& {name}");
    keep.onPick?.();
    expect(runner).toHaveBeenCalledOnce();
    expect(JSON.stringify(runner.mock.calls)).not.toContain("Work");
  });

  it("show on a root folder only when Rust says it is one", async () => {
    rust.met = () => Promise.resolve({ alpha: [] });
    expect(await named("Work", [KEEP, ROOT])).toHaveLength(1);
    rust.met = () => Promise.resolve({ alpha: ["root"] });
    const labels = (await named("Work", [KEEP, ROOT])).map((one) => one.label);
    expect(labels).toEqual(["Keep Work", "Share Work"]);
  });
});

describe("where in Agents a folder stands", () => {
  const folder = (id: string, name: string, parent: string | null, more: Partial<Folded> = {}) =>
    ({ id, name, parent, icon: null, ...more }) as Folded;
  const theirs = { computer: undefined, mine: true, room: true };
  const folders = [
    folder("A", AGENTS_NAME, null, { icon: AGENTS_ICON }),
    folder("C", "Claude", "A"),
    folder("S", "skills", "C"),
    folder("G", "Global", "A"),
    folder("M", "desk", "A", { agents: { computer: "Desk", mine: true, room: false } }),
    folder("MC", "Claude", "M", { agents: theirs }),
    folder("O", "lap", "A", { agents: { computer: "Laptop", mine: false, room: false } }),
    folder("OC", "Claude", "O", { agents: { mine: false, room: true } }),
    folder("X", "Elsewhere", null),
  ];
  const state = (allOn: boolean, on = true) =>
    ({
      folder: "A",
      held: 1,
      consented: true,
      allOn,
      assistants: [{ id: "claude", on }],
    }) as unknown as AgentsState;
  const at = (id: string, now: AgentsState) =>
    agentsAt(folders.find((one) => one.id === id) as Folded, folders, now);

  it("says the root with whether it syncs, and nothing before anything was brought", () => {
    expect(at("A", state(true))).toEqual({ at: "root", syncs: true });
    expect(at("A", state(false))).toEqual({ at: "root", syncs: false });
    const nothing = { ...state(false), held: 0, consented: false };
    expect(at("A", nothing)).toBeNull();
  });

  it("says the assistant of this computer for its folder and those inside it", () => {
    const claude = { at: "assistant", id: "claude", name: "Claude", syncs: true };
    for (const id of ["C", "S", "MC"]) expect(at(id, state(true)), id).toEqual(claude);
    expect(at("C", state(true, false))).toEqual({ ...claude, syncs: false });
    expect(at("C", state(false))).toEqual({ ...claude, syncs: null });
  });

  it("says nothing of another computer, of a folder of no assistant or outside Agents", () => {
    for (const id of ["G", "M", "O", "OC", "X"]) expect(at(id, state(true)), id).toBeNull();
  });
});

describe("the options for Agents of a plugin that is not one of Tisty's own", () => {
  it("name the assistant and give its command the agent, as those of Agents do", () => {
    setOpen([
      plugin("someone-else", {
        bars: [
          bar("pause", {
            where: "folder",
            title: "Stop {name}",
            when: { agents: "assistant", syncs: true },
          }),
        ],
      }),
    ]);
    const at: AgentsAt = { at: "assistant", id: "codex", name: "Codex", syncs: true };
    const all = barChoices(
      "folder",
      seen({ "someone-else": null }),
      { folder: "F1" },
      failWith,
      at,
    );

    expect(all.map((one) => one.label)).toEqual(["Stop Codex"]);
    all[0].onPick?.();

    const said = JSON.stringify(runner.mock.calls);
    expect(said).toContain('"someone-else"');
    expect(said).toContain('"agent":"codex"');
  });
});
