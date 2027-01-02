import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { Folded, Papers } from "../core";

const rust = vi.hoisted(() => ({ ways: [] as unknown[] }));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string) => {
    if (cmd === "plugin_sheet_ways") return rust.ways;
    if (cmd === "agents_state")
      return { folder: "A", held: 0, consented: false, allOn: false, assistants: [] };
    return cmd === "agents_rows" ? [] : null;
  },
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => undefined) }));

import { AGENTS_FIRST } from "../agentsSync";
import { folderChoices, type Hands, hereChoices, newDocAt } from "../docMenus";
import { adopt } from "../locales";
import { pageStands } from "../plugins/kept/folders";
import { setOpen } from "../plugins/kept/opened";
import { seeWays } from "../plugins/kept/sheets";
import { tellWent } from "../plugins/running/went";
import SideRail from "../ui/SideRail";
import Tree from "../ui/Tree";

const folder = (id: string, name: string, more: Partial<Folded> = {}): Folded => ({
  id,
  name,
  parent: null,
  icon: null,
  holds: 1,
  archived: false,
  away: false,
  ...more,
});
const ROOT = folder("A", "AGENTS", { icon: "robot", holds: 0 });
const CLAUDE = folder("C", "Claude", { parent: "A", rules: true });
const bare: Papers = { folders: [folder("W", "work")], docs: [] };
const empty: Papers = { folders: [ROOT, folder("W", "work")], docs: [] };

const keeps = async (tree: object | null, between = () => {}) => {
  const plugins = tree
    ? [
        {
          id: "board",
          name: "Board",
          print: "1",
          provenance: "listed",
          granted: ["ui.trees"],
          contributes: {
            commands: [],
            views: [],
            bars: [],
            blocks: [],
            trees: [{ id: "agents", root: "agents", ...tree }],
          },
        } as unknown as OpenPlugin,
      ]
    : [];
  rust.ways = tree
    ? [{ kind: "folder:agents", plugin: "board", plain: false, others: [], fresh: [] }]
    : [];
  await act(async () => setOpen(plugins));
  between();
  await act(async () => seeWays(plugins));
};

const LOOK = { folder: { title: "Helpers", icon: "star" }, page: "folder.html" };
const first = vi.fn();

beforeEach(() => {
  adopt("en");
  first.mockClear();
  window.addEventListener(AGENTS_FIRST, first);
});
afterEach(async () => {
  cleanup();
  window.removeEventListener(AGENTS_FIRST, first);
  tellWent([]);
  pageStands("agents", "board 1", true);
  await keeps(null);
});

describe("the row of a folder that a plugin keeps", () => {
  const tree = (papers: Papers) => {
    const hands = { onHere: vi.fn(), onRoot: vi.fn() };
    render(<Tree papers={papers} onOpen={vi.fn()} onFile={vi.fn()} {...hands} />);
    return hands;
  };

  it("stands before the folder is made, by its name, and opens the page", async () => {
    await keeps(LOOK);
    const { onRoot } = tree(bare);
    await userEvent.click(screen.getByRole("button", { name: /^Helpers/ }));
    expect(onRoot).toHaveBeenCalledWith("agents");
    expect(first).not.toHaveBeenCalled();
  });

  it("takes the name and opens the page though who keeps the folder is known after it was drawn", async () => {
    let onRoot = vi.fn();
    await keeps(LOOK, () => {
      onRoot = tree(bare).onRoot;
    });
    await userEvent.click(screen.getByRole("button", { name: /^Helpers/ }));
    expect(onRoot).toHaveBeenCalledWith("agents");
    await keeps({ ...LOOK, folder: { title: "Crew", icon: "star" } });
    expect(screen.getByRole("button", { name: /^Crew/ })).toBeTruthy();
  });

  it("stands too with Tisty's own turned off", async () => {
    tellWent(["agents"]);
    await keeps(LOOK);
    tree(bare);
    expect(screen.getByRole("button", { name: /^Helpers/ })).toBeTruthy();
  });

  it("opens a folder with nothing brought like any other, by the name its keeper gives", async () => {
    await keeps(LOOK);
    const { onHere } = tree(empty);
    await userEvent.click(await screen.findByRole("button", { name: /^Helpers/ }));
    expect(onHere).toHaveBeenCalledWith("A");
    expect(first).not.toHaveBeenCalled();
  });

  it("is not picked up to be moved where its keeper leaves that out", async () => {
    const papers: Papers = { folders: [ROOT, CLAUDE, folder("W", "work")], docs: [] };
    render(<Tree papers={papers} onOpen={vi.fn()} onFile={vi.fn()} onMove={vi.fn()} unfolded />);
    const picksUp = () =>
      fireEvent.keyDown(screen.getByRole("button", { name: "Claude" }), {
        key: "x",
        ctrlKey: true,
      });
    const held = () =>
      screen.queryAllByRole("status").some((one) => one.textContent?.includes("Claude"));
    await keeps({ hides: ["move"] });
    picksUp();
    expect(held()).toBe(false);
    await keeps({});
    picksUp();
    expect(held()).toBe(true);
  });

  it("draws no row for a folder not made where its keeper has no page", async () => {
    await keeps({});
    tree(bare);
    expect(screen.getByRole("button", { name: "work" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /^Agents/ })).toBeNull();
    expect(first).not.toHaveBeenCalled();
  });

  it("opens the page from the folded sidebar, known before or after it was drawn", async () => {
    const onRoot = vi.fn();
    const rail = () =>
      void render(
        <SideRail
          lists={[]}
          papers={bare}
          counts={{}}
          chosen={{ named: "tasks" }}
          onChoose={vi.fn()}
          onReveal={vi.fn()}
          onRoot={onRoot}
        />,
      );
    await keeps(LOOK, rail);
    await userEvent.click(screen.getByTitle("Helpers"));
    expect(onRoot).toHaveBeenCalledWith("agents");
  });
});

describe("the menus of a folder that a plugin keeps", () => {
  const h = {
    papers: { folders: [ROOT, CLAUDE, folder("W", "work")], docs: [] },
  } as unknown as Hands;
  const keys = (all: readonly { key: string }[]) => all.map((one) => one.key);

  it("leave out what it hides, in the folder and in those under it", async () => {
    await keeps({});
    const whole = keys(folderChoices(CLAUDE, h));
    expect(whole).toContain("newRule");
    await keeps({ hides: ["new-doc"] });
    expect(keys(folderChoices(CLAUDE, h))).toStrictEqual(whole.filter((one) => one !== "newRule"));
    expect(folderChoices(CLAUDE, h)[0].apart).toBeFalsy();
    const newDoc = vi.fn();
    const anywhere = hereChoices({ ...h, newDoc } as Hands, "C");
    expect(keys(anywhere)).toStrictEqual(keys(hereChoices(h)));
    anywhere.find((one) => one.key === "newDoc")?.onPick?.();
    expect(newDoc).toHaveBeenCalledWith(undefined);
  });

  it("offer a new rule only in a folder that reads rules and that a plugin keeps", async () => {
    const work = h.papers.folders[2];
    const called = (all: readonly { key: string; label: string }[], key: string) =>
      all.find((one) => one.key === key)?.label;
    expect(keys(folderChoices(CLAUDE, h))).not.toContain("newRule");
    expect(keys(folderChoices(CLAUDE, h))).not.toContain("newDoc");
    expect(keys(hereChoices(h, "C"))).toStrictEqual(keys(hereChoices(h)));

    await keeps({});
    expect(called(folderChoices(CLAUDE, h), "newRule")).toBe("New rule");
    expect(keys(hereChoices(h, "C"))).toStrictEqual(["newRule", "newDoc"]);
    expect(called(hereChoices(h, "C"), "newDoc")).toBe("New document");
    expect(keys(hereChoices(h, "A"))).toStrictEqual(keys(hereChoices(h)));
    expect(keys(folderChoices(work, h))).not.toContain("newRule");
    expect(keys(hereChoices(h, "W"))).not.toContain("newRule");
    const shelved = folderChoices({ ...CLAUDE, away: true }, {
      ...h,
      papers: { folders: [ROOT, { ...CLAUDE, away: true }], docs: [] },
    } as Hands);
    expect(shelved.find((one) => one.key === "newRule")?.off).toBe(true);
  });

  it("make the new rule in its folder and the new document in none", async () => {
    await keeps({});
    const newDoc = vi.fn();
    const offered = hereChoices({ ...h, newDoc } as Hands, "C");
    offered.find((one) => one.key === "newRule")?.onPick?.();
    expect(newDoc).toHaveBeenLastCalledWith("C");
    offered.find((one) => one.key === "newDoc")?.onPick?.();
    expect(newDoc).toHaveBeenLastCalledWith(undefined);
  });

  it("leave any other folder as it was", async () => {
    const work = h.papers.folders[2];
    const whole = keys(folderChoices(work, h));
    await keeps({ hides: ["new-doc", "new-folder", "import", "rename", "move", "pack"] });
    expect(keys(folderChoices(work, h))).toStrictEqual(whole);
  });

  it("are whole again once its page fails", async () => {
    await keeps({ ...LOOK, hides: ["new-doc"] });
    pageStands("agents", "board 1", false);
    expect(keys(folderChoices(CLAUDE, h))).toContain("newRule");
  });

  it("keep out what another plugin hides, though the page of the one before failed", async () => {
    pageStands("agents", "alfa 1", false);
    await keeps({ hides: ["new-doc"] });
    expect(keys(folderChoices(CLAUDE, h))).not.toContain("newRule");
  });

  it("go with the shortcut: while Agents is open a new document is made in no folder", async () => {
    expect(newDocAt("C", h.papers)).toBeUndefined();
    await keeps({});
    expect(newDocAt("A", h.papers)).toBeUndefined();
    expect(newDocAt("C", h.papers)).toBeUndefined();
    expect(newDocAt("W", h.papers)).toBe("W");
    expect(newDocAt(null, h.papers)).toBeUndefined();
  });

  it("offer what goes in no folder when nothing is left to make in it", async () => {
    await keeps({ hides: ["new-doc", "import"] });
    const newDoc = vi.fn();
    const makeFolderIn = vi.fn();
    const offered = hereChoices({ ...h, newDoc, makeFolderIn }, "A");
    for (const key of ["newDoc", "newFolder"]) offered.find((one) => one.key === key)?.onPick?.();
    expect(newDoc.mock.calls[0][0]).toBeUndefined();
    expect(makeFolderIn).toHaveBeenCalledWith(undefined);
  });
});
