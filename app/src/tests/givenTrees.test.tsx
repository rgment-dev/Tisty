import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { TreeRow } from "tisty-api";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { TreeStanding } from "../api/pluginTrees";
import type { Filed, Folded, Papers } from "../core";
import { showAll } from "../hiding";
import { adopt, fill, t } from "../locales";
import { setOpen, setRunner } from "../plugins/host";
import { readTrees } from "../plugins/trees";
import Tree from "../ui/Tree";

const ipc = vi.hoisted(() => ({ trees: [] as unknown[] }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    if (cmd === "plugin_trees") return Promise.resolve(ipc.trees);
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
