import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { TreeRow } from "tisty-api";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { TreeStanding } from "../api/pluginTrees";
import type { Filed, Folded, Papers } from "../core";
import { showAll } from "../hiding";
import { adopt, fill, t } from "../locales";
import { readTrees } from "../plugins/calls/interface/trees";
import { setOpen, setRunner } from "../plugins/kept/opened";
import Tree from "../ui/Tree";

const ipc = vi.hoisted(() => ({ trees: [] as unknown, asked: 0 }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    if (cmd === "plugin_trees") {
      ipc.asked += 1;
      return Promise.resolve(ipc.trees);
    }
    if (cmd === "places_rules") {
      const open = { makes: ["doc"], pages: true, moves: true, copies: true };
      return Promise.resolve({ plain: open, agents: open, ideas: open, diary: open });
    }
    if (cmd === "doc_place") return Promise.resolve({ cards: false, agentsFile: false });
    return Promise.resolve(cmd === "plugin_kept" || cmd.startsWith("doc_") ? null : []);
  },
}));

const folder = (id: string, name: string) =>
  ({
    id,
    name,
    parent: null,
    icon: null,
    color: null,
    holds: 1,
    archived: false,
    away: false,
  }) as Folded;

const doc = (id: string, at: string): Filed => ({
  id,
  file: `f-${id}`,
  title: `raw ${id}`,
  folder: at,
  archived: false,
  away: false,
  wrote: "2026-11-19T10:00:00Z",
});

const PAPERS: Papers = {
  folders: [folder("H", "Home"), folder("W", "Work")],
  docs: [doc("h1", "H"), doc("h2", "H"), doc("w1", "W"), doc("w2", "W")],
};

const plugin = (id: string, name: string): OpenPlugin =>
  ({
    id,
    name,
    print: "1",
    provenance: "listed",
    granted: ["ui.trees", "ui.commands"],
    contributes: {
      commands: [{ id: "add", title: "Add" }],
      views: [],
      bars: [],
      blocks: [],
      trees: [
        {
          id: "shelves",
          root: "chosen",
          sections: [{ id: "picked", title: `Picked by ${name}` }],
          actions: [{ id: "new", title: `New in ${name}`, command: "add" }],
        },
      ],
    },
  }) as unknown as OpenPlugin;

const rows = (named: string): TreeRow[] => [
  {
    kind: "section",
    id: "picked",
    add: { action: "new" },
    rows: [{ kind: "doc", id: `f-${named}` }],
  },
  { kind: "action", id: "new" },
];

const standing = (by: string, at: string, named: string): TreeStanding => ({
  plugin: by,
  tree: "shelves",
  root: "chosen",
  folder: at,
  rows: rows(named),
  unsure: [],
});

const BOTH = [standing("alfa", "H", "h2"), standing("beta", "W", "w2")];

const stand = (trees: TreeStanding[]) => {
  ipc.trees = trees;
  return act(() => readTrees());
};

const inside = (id: string) => document.getElementById(`holds-${id}`) as HTMLElement;

const namedIn = (id: string) =>
  [...inside(id).querySelectorAll("[data-row]")].map((one) => one.getAttribute("data-row"));

const drawn = async () => {
  render(<Tree papers={PAPERS} onOpen={vi.fn()} onFile={vi.fn()} unfolded />);
  await screen.findByRole("button", { name: "raw h1" });
};

const runner = vi.fn(() => Promise.resolve(null));

beforeEach(() => {
  adopt("en");
  showAll();
  runner.mockClear();
  setRunner(runner);
  setOpen([plugin("alfa", "Alfa"), plugin("beta", "Beta")]);
});

afterEach(async () => {
  cleanup();
  await stand([]);
  setRunner(null);
  setOpen(null);
});

describe("the rows of a plugin in a folder the person gave it", () => {
  it("are drawn inside that folder, before the documents no row names, each drawn once", async () => {
    await stand([standing("alfa", "H", "h2")]);
    await drawn();

    const names = namedIn("H");
    expect(names).toContain("section:H:plugin:picked");
    expect(names.filter((one) => one === "h2")).toHaveLength(1);
    expect(names.indexOf("h2")).toBeLessThan(names.indexOf("h1"));
    expect(namedIn("W")).toEqual(["w1", "w2"]);
  });

  it("are those of each plugin in its own folder, with its name said once there", async () => {
    await stand(BOTH);
    await drawn();

    for (const [at, name, other] of [
      ["H", "Alfa", "Beta"],
      ["W", "Beta", "Alfa"],
    ]) {
      const held = within(inside(at));
      expect(held.getByText(`Picked by ${name}`)).toBeTruthy();
      expect(held.queryByText(`Picked by ${other}`)).toBeNull();
      expect(held.getAllByText(fill("pluginSheetBy", name))).toHaveLength(1);
    }
  });

  it("leave the folder as any other once they are gone", async () => {
    await stand(BOTH);
    await drawn();
    expect(within(inside("H")).getByText(fill("pluginSheetBy", "Alfa"))).toBeTruthy();

    await stand([]);

    expect(namedIn("H")).toEqual(["h1", "h2"]);
    expect(screen.queryByText(fill("pluginSheetBy", "Alfa"))).toBeNull();
    expect(screen.queryByText("Picked by Alfa")).toBeNull();
    expect(within(inside("H")).queryByText(t("folderEmpty"))).toBeNull();
  });

  it.each([
    ["H", "alfa", "Alfa"],
    ["W", "beta", "Beta"],
  ])("run from folder %s the command of the plugin that put them", async (at, id, name) => {
    await stand(BOTH);
    await drawn();
    const held = within(inside(at));
    const [first, second] = held.getAllByRole("button", { name: new RegExp(`New in ${name}`) });

    fireEvent.click(first);
    fireEvent.click(second);

    expect(runner.mock.calls).toEqual([
      [id, { command: "add" }],
      [id, { command: "add" }],
    ]);
  });
});

describe("the rows that ask Tisty for documents", () => {
  const many = Array.from({ length: 130 }, (_, n) => doc(`m${n}`, "H"));
  const group = {
    kind: "group",
    name: "All",
    rows: many.map(({ file }) => ({ kind: "doc", id: file })),
  };
  const asks = (more: Partial<TreeStanding> = {}): TreeStanding => ({
    ...standing("alfa", "H", "h2"),
    rows: [group as TreeRow],
    asks: true,
    ...more,
  });
  const shown = async (papers: Papers) => {
    render(<Tree papers={papers} onOpen={vi.fn()} onFile={vi.fn()} />);
    fireEvent.click(await screen.findByRole("button", { name: fill("openFolder", "Home") }));
  };

  it("show a hundred at once, say how many more there are and open them", async () => {
    await stand([asks()]);
    await shown({ ...PAPERS, docs: many });
    expect(namedIn("H").filter((one) => one?.startsWith("m") && !one.includes(":"))).toHaveLength(
      100,
    );

    fireEvent.click(screen.getByRole("button", { name: fill("moreHere", "30") }));

    expect(namedIn("H")).toEqual(many.map(({ id }) => id));
    await waitFor(() => expect(document.activeElement?.getAttribute("data-row")).toBe("m100"));
  });

  it("open what holds the document that is open", async () => {
    await stand([asks()]);
    const papers = { ...PAPERS, docs: many };
    render(<Tree papers={papers} open="f-m120" onOpen={vi.fn()} onFile={vi.fn()} />);
    fireEvent.click(await screen.findByRole("button", { name: fill("openFolder", "Home") }));
    expect(namedIn("H")).toHaveLength(130);
  });

  it("draw every row at once where a plugin names each document", async () => {
    await stand([asks({ asks: undefined })]);
    await shown({ ...PAPERS, docs: many });
    expect(namedIn("H")).toEqual(many.map(({ id }) => id));
  });

  it("say why one goes after them", async () => {
    await stand([asks({ rows: rows("h2"), apart: { "f-h1": "strange" } })]);
    await shown(PAPERS);
    const row = screen.getByRole("button", { name: "raw h1" }).parentElement as HTMLElement;
    expect(within(row).getByRole("img", { name: t("pluginTreeStrange") })).toBeTruthy();
    expect(within(inside("H")).getAllByRole("img", { name: /Not sorted/ })).toHaveLength(1);
  });

  it("are asked for once more, and not once each, for what changes while Tisty answers", async () => {
    let answer: (trees: TreeStanding[]) => void = () => {};
    ipc.trees = new Promise((done) => {
      answer = done;
    });
    ipc.asked = 0;
    const all = [readTrees(), readTrees(), readTrees()];
    expect(ipc.asked).toBe(1);
    ipc.trees = [];
    await act(async () => {
      answer([]);
      await Promise.all(all);
    });
    expect(ipc.asked).toBe(2);
    await readTrees();
    expect(ipc.asked).toBe(3);
  });

  it("are asked for again after an answer that never came", async () => {
    vi.useFakeTimers();
    try {
      ipc.trees = new Promise(() => {});
      const lost = readTrees();
      await vi.advanceTimersByTimeAsync(15_000);
      await lost;
      ipc.trees = [];
      ipc.asked = 0;
      await readTrees();
      expect(ipc.asked).toBe(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("are drawn from an answer that came late, and not over a newer one", async () => {
    await drawn();
    vi.useFakeTimers();
    try {
      const answers: ((trees: TreeStanding[]) => void)[] = [];
      const waits = async () => {
        ipc.trees = new Promise((done) => {
          answers.push(done);
        });
        const lost = readTrees();
        await vi.advanceTimersByTimeAsync(15_000);
        await lost;
      };
      await waits();
      await waits();
      await act(async () => answers[1]([standing("beta", "W", "w2")]));
      expect(screen.getByText("Picked by Beta")).toBeTruthy();
      await act(async () => answers[0]([standing("alfa", "H", "h2")]));
      expect(screen.queryByText("Picked by Alfa")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });
});
