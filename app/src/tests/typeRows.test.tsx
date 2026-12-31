import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { ItemNow } from "../api/plugins";
import type { Filed, Papers } from "../core";
import { hide, rowKey, showAll } from "../hiding";
import { sheetChoices } from "../plugins/calls/interface/pluginChoices";
import { readRows, setRows } from "../plugins/calls/interface/rows";
import { readItems } from "../plugins/kept/items";
import { setOpen } from "../plugins/kept/opened";
import { chooseSheet } from "../plugins/sheets";
import Folder from "../ui/Folder";
import Tree from "../ui/Tree";
import { sheetsOpen } from "./carriedOpen";

const KIND = "cookbook/recipe";
const ipc = vi.hoisted(() => ({
  items: [] as ItemNow[],
  rows: [] as { kind: string; plugin: string }[],
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (name: string) =>
    Promise.resolve(
      name === "plugin_items" ? ipc.items : name === "plugin_sheet_rows" ? ipc.rows : [],
    ),
}));

const cookbook: OpenPlugin = sheetsOpen("cookbook", KIND, {
  name: "Cookbook",
  granted: ["ui.sheets", "ui.commands"],
  contributes: {
    commands: [{ id: "new", title: "New recipe" }],
    views: [],
    bars: [],
    blocks: [],
    sheets: [
      {
        kind: KIND,
        entry: "sheet.html",
        row: { title: "Recipes", icon: "leaf" },
        menu: ["new"],
      },
    ],
  },
});
const MINE = [{ kind: KIND, plugin: "cookbook" }];

const doc = (id: string, title: string, more: Partial<Filed> = {}): Filed => ({
  id,
  file: `f-${id}`,
  title,
  folder: null,
  archived: false,
  away: false,
  ...more,
});
const papers: Papers = {
  folders: [],
  docs: [
    doc("2", "Soup", { kinds: [KIND] }),
    doc("1", "My cookbook", { kinds: [KIND] }),
    doc("3", "Loose"),
  ],
};

const drawn = (props: Partial<React.ComponentProps<typeof Tree>> = {}) =>
  render(<Tree papers={papers} onOpen={vi.fn()} onFile={vi.fn()} onRow={vi.fn()} {...props} />);
const row = () => screen.queryByRole("button", { name: /^Recipes/ });

const saying = async (more: Partial<ItemNow>) => {
  const as = { hidden: false, disabled: false, active: false, count: 0 };
  ipc.items = [{ plugin: "cookbook", kind: "row", id: KIND, ...as, ...more }];
  await readItems();
};

beforeEach(() => {
  setOpen([cookbook]);
  setRows(MINE);
});
afterEach(async () => {
  ipc.items = [];
  ipc.rows = [];
  await readItems();
  showAll();
  setRows([]);
  setOpen(null);
});

describe("the row of a type a plugin brings", () => {
  it("is the oldest of its documents, under the plugin's title, with the others inside it", () => {
    const onOpen = vi.fn();
    drawn({ onOpen });
    const mine = row() as HTMLElement;

    expect(mine.dataset.row).toBe("1");
    expect(screen.queryByRole("button", { name: "My cookbook" })).toBeNull();
    fireEvent.click(mine);
    expect(onOpen).toHaveBeenCalledWith(papers.docs[1]);

    expect(screen.queryByRole("button", { name: "Soup" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Show the pages of Recipes" }));
    const held = mine.closest("li") as HTMLElement;
    expect(within(held).getByRole("button", { name: "Soup" })).toBeTruthy();
  });

  it("stands with no document yet, and asks for one when it is pressed", () => {
    const [onRow, onRowMenu] = [vi.fn(), vi.fn()];
    drawn({ papers: { folders: [], docs: [] }, onRow, onRowMenu });
    fireEvent.click(row() as HTMLElement);
    fireEvent.contextMenu(row() as HTMLElement);

    const said = expect.objectContaining({ kind: KIND, title: "Recipes" });
    expect(onRow).toHaveBeenCalledWith(said);
    expect(onRowMenu).toHaveBeenCalledWith(said, expect.anything());
  });

  it("says what its number means to the pointer and reads it in place of the number", async () => {
    await saying({ count: 3, countLabel: "3 recipes wait" });
    drawn({ papers: { folders: [], docs: [] } });

    const counted = screen.getByTitle("3 recipes wait");
    expect(counted.querySelector("[aria-hidden]")?.textContent).toBe("3");
    expect(screen.getByRole("button", { name: /^Recipes ?3 recipes wait$/ })).toBeTruthy();
  });

  it("reads what its number means on a row its main document opens too", async () => {
    await saying({ count: 3, countLabel: "3 recipes wait" });
    drawn();

    expect(screen.getByRole("button", { name: /3 recipes wait/ })).toBeTruthy();
  });

  it("shows the number its plugin gives it, and goes when the plugin or the person hides it", async () => {
    await saying({ count: 1200 });
    const { unmount } = drawn();
    expect(row()?.textContent).toBe("Recipes999+");
    unmount();

    await saying({ hidden: true });
    const hiddenByIt = drawn({ unfolded: true });
    expect(row()).toBeNull();
    expect(screen.getByRole("button", { name: "Soup" })).toBeTruthy();
    hiddenByIt.unmount();

    await saying({});
    hide(rowKey(KIND));
    drawn();
    expect(row()).toBeNull();
  });

  it("opens and folds with the arrows, with a document of its own or without", () => {
    for (const mains of [undefined, new Map<string, string>()]) {
      const { unmount } = drawn({ mains });
      fireEvent.keyDown(row() as HTMLElement, { key: "ArrowRight" });
      expect(screen.getByRole("button", { name: "Soup" })).toBeTruthy();
      fireEvent.keyDown(row() as HTMLElement, { key: "ArrowLeft" });
      expect(screen.queryByRole("button", { name: "Soup" })).toBeNull();
      unmount();
    }
  });

  it("takes no neighbour for a folder it is not drawn in, and that folder is not called empty", () => {
    const kitchen = { id: "K", name: "Kitchen", parent: null, icon: null, holds: 1 };
    const inside = [doc("1", "Soup", { kinds: [KIND], folder: "K" })];
    drawn({ papers: { folders: [{ ...kitchen, archived: false, away: false }], docs: inside } });
    expect(row()?.closest("[data-drop-kind]")?.hasAttribute("data-drop")).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "Open Kitchen" }));
    expect(screen.queryByText("empty")).toBeNull();
  });

  it("leaves its documents where they were with no plugin to show them", () => {
    setRows([]);
    drawn({ unfolded: true });
    expect(row()).toBeNull();
    expect(screen.getByRole("button", { name: "My cookbook" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Soup" })).toBeTruthy();
  });

  it("keeps the name of what a filter finds when the document it opens is not among it", () => {
    const left = { folders: [], docs: [papers.docs[0]] };
    drawn({ papers: left, mains: new Map([[KIND, "f-1"]]), unfolded: true });
    expect(screen.getByRole("button", { name: "Soup" })).toBeTruthy();
    expect(row()?.dataset.row).toBe(rowKey(KIND));
  });

  it("takes its documents out of the loose ones", () => {
    render(
      <Folder folder={null} folders={[]} docs={papers.docs} onOpen={vi.fn()} onHere={vi.fn()} />,
    );
    expect(screen.getByText("Loose")).toBeTruthy();
    expect(screen.queryByText("Soup")).toBeNull();
  });

  it("offers the commands of its menu, with nobody else to choose from", () => {
    expect(sheetChoices(KIND, vi.fn()).map((one) => one.label)).toEqual(["New recipe"]);
  });
});

describe("who shows each type", () => {
  it("is asked again once the person chooses another plugin", async () => {
    setRows([]);
    ipc.rows = MINE;
    drawn();
    expect(row()).toBeNull();
    await chooseSheet(KIND, "cookbook");
    await waitFor(() => expect(row()).toBeTruthy());
  });

  it("holds its documents back until it is known, even after a look with no plugins", async () => {
    await readRows([]);
    drawn({ unfolded: true });
    expect(screen.queryByRole("button", { name: "Soup" })).toBeNull();
    expect(screen.getByRole("button", { name: "Loose" })).toBeTruthy();
  });

  it("is not asked while no plugin gives a row", async () => {
    ipc.rows = MINE;
    await readRows([sheetsOpen("plain", "plain/page")]);
    drawn();
    expect(row()).toBeNull();
  });
});
