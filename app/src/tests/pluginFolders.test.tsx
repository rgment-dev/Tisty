import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { FolderWay, FolderWays, Shower } from "../api/pluginFolders";

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: unknown }[],
  answer: (_cmd: string): Promise<unknown> => Promise.resolve(null),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: unknown) => {
    ipc.calls.push({ cmd, args });
    return ipc.answer(cmd);
  },
}));

import { adopt, fill, t } from "../locales";
import {
  anyFolderWay,
  seeFolderWays,
  useFolderWays,
  withFolderHere,
} from "../plugins/kept/folderWays";
import { offered } from "../settingsRows";
import PluginFolders from "../ui/PluginFolders";

const plugins = [
  { id: "board", name: "Board" },
  { id: "shelf", name: "Shelf" },
];
const board: Shower = { id: "board", name: "Board", asleep: false };
const gone: Shower = { id: "old", name: "Old", asleep: true };

const way = (over: Partial<FolderWay> = {}): FolderWay => ({
  folder: "f1",
  name: "Casa",
  own: true,
  by: board,
  ...over,
});

const ways = (over: Partial<FolderWays> = {}): FolderWays => ({
  offered: plugins,
  chosen: [],
  free: [],
  ...over,
});

let kept: FolderWays | null = null;
const rust = (cmd: string) => Promise.resolve(cmd === "plugin_folders" ? kept : null);

const called = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);

const learned = async (next: FolderWays | null) => {
  kept = next;
  await act(() => seeFolderWays());
};

const drawn = async (next: FolderWays, fail = vi.fn()) => {
  await learned(next);
  const view = render(<PluginFolders fail={fail} />);
  await act(async () => {});
  return view;
};

const select = () => screen.getByRole("combobox") as HTMLSelectElement;
const options = () =>
  within(select())
    .getAllByRole("option")
    .map((one) => one.textContent);

beforeEach(() => {
  adopt("en");
  ipc.calls = [];
  ipc.answer = rust;
  kept = null;
});
afterEach(async () => {
  cleanup();
  ipc.answer = rust;
  await learned(null);
});

function Seen() {
  return <p data-testid="seen">{useFolderWays().offered.map((one) => one.name)}</p>;
}

describe("what the window learns of who shows each folder", () => {
  it("counts a null answer as nothing", async () => {
    await learned(ways({ chosen: [way()] }));
    render(<Seen />);

    await learned(null);

    expect(screen.getByTestId("seen").textContent).toBe("");
    expect(anyFolderWay()).toBe(false);
  });

  it("never lets a late older answer replace a newer one", async () => {
    const answers: ((value: FolderWays) => void)[] = [];
    ipc.answer = () => new Promise((done) => answers.push(done));
    render(<Seen />);

    await act(async () => {
      const older = seeFolderWays();
      const newer = seeFolderWays();
      answers[1](ways({ offered: [{ id: "new", name: "Newer" }] }));
      await newer;
      answers[0](ways({ offered: [{ id: "old", name: "Older" }] }));
      await older;
    });

    expect(screen.getByTestId("seen").textContent).toBe("Newer");
  });

  it("does not ask of a folder while nobody shows folders", async () => {
    await learned(ways({ offered: [], chosen: [way({ by: gone })] }));
    const then = vi.fn();

    withFolderHere("f1", then);

    expect(then).toHaveBeenCalledWith(null);
    expect(called("plugin_folder")).toHaveLength(0);
  });

  it("asks of the folder and hands back what Rust says", async () => {
    await learned(ways());
    const here = { offered: plugins, way: way() };
    ipc.answer = () => Promise.resolve(here);
    const then = vi.fn();

    withFolderHere("f1", then);

    await waitFor(() => expect(then).toHaveBeenCalledWith(here));
    expect(called("plugin_folder").map((one) => one.args)).toEqual([{ folder: "f1" }]);
  });

  it("answers null when that question fails", async () => {
    await learned(ways());
    ipc.answer = () => Promise.reject({ code: "notAllowed" });
    const then = vi.fn();

    withFolderHere("f1", then);

    await waitFor(() => expect(then).toHaveBeenCalledWith(null));
    expect(then).toHaveBeenCalledTimes(1);
  });

  it("opens only the menu asked for last, however late the earlier answer comes", async () => {
    await learned(ways());
    const answers: ((value: unknown) => void)[] = [];
    ipc.answer = () => new Promise((done) => answers.push(done));
    const first = vi.fn();
    const second = vi.fn();

    withFolderHere("f1", first);
    withFolderHere("f2", second);
    answers[1]({ offered: plugins, way: way({ folder: "f2" }) });
    answers[0]({ offered: plugins, way: way() });

    await waitFor(() => expect(second).toHaveBeenCalledTimes(1));
    await act(async () => {});
    expect(first).not.toHaveBeenCalled();
  });
});

describe("the folders row of Settings", () => {
  it("is offered only when somebody can show a folder or one was already chosen", async () => {
    expect(offered("pluginFolders")).toBe(false);

    await learned(ways());
    expect(offered("pluginFolders")).toBe(true);

    await learned(ways({ offered: [], chosen: [way({ by: gone })] }));
    expect(offered("pluginFolders")).toBe(true);

    await learned(ways({ offered: [] }));
    expect(offered("pluginFolders")).toBe(false);
  });
});

describe("the folders card in Settings", () => {
  it("draws nothing with nothing offered and nothing chosen", async () => {
    const { container } = await drawn(ways({ offered: [], free: [{ id: "f9", name: "Free" }] }));

    expect(container.innerHTML).toBe("");
  });

  it("reads the folders again as it opens", async () => {
    await learned(ways());
    kept = ways({ chosen: [way({ name: "Renamed" })] });

    render(<PluginFolders fail={vi.fn()} />);

    expect(await screen.findByText("Renamed")).toBeTruthy();
  });

  it("reads them once more when a plugin came, went or changed", async () => {
    await learned(ways({ chosen: [way()] }));
    const view = render(<PluginFolders fail={vi.fn()} turn={0} />);
    await act(async () => {});
    kept = ways();

    view.rerender(<PluginFolders fail={vi.fn()} turn={1} />);

    await waitFor(() => expect(screen.queryByRole("combobox")).toBeNull());
  });

  it("has one line for each chosen folder, with who shows it selected", async () => {
    await drawn(
      ways({
        chosen: [
          way(),
          way({ folder: "f2", name: "Work", by: undefined, above: { name: "Home", by: board } }),
        ],
      }),
    );

    const lines = screen.getAllByRole("combobox") as HTMLSelectElement[];
    expect(lines.map((one) => one.value)).toEqual(["board", ""]);
    expect(screen.getByRole("combobox", { name: "Casa" })).toBe(lines[0]);
    expect(screen.getByRole("combobox", { name: "Work" })).toBe(lines[1]);
    expect(
      within(lines[0])
        .getAllByRole("option")
        .map((one) => one.textContent),
    ).toEqual([t("pluginFolderTisty"), "Board", "Shelf"]);
    expect(lines[1].selectedOptions[0].textContent).toBe(t("pluginFolderTisty"));
  });

  it.each([
    [
      "another plugin",
      "Shelf",
      "plugin_folder_choose",
      { folder: "f1", plugin: "shelf" },
      way({ by: { id: "shelf", name: "Shelf", asleep: false } }),
      "shelf",
    ],
    [
      "Tisty",
      "Tisty",
      "plugin_folder_choose",
      { folder: "f1", plugin: null },
      way({ by: undefined, above: { name: "Home", by: board } }),
      "",
    ],
  ])("hands the folder to %s", async (_who, label, cmd, args, after, value) => {
    await drawn(ways({ chosen: [way()] }));
    kept = ways({ chosen: [after] });

    await userEvent.selectOptions(select(), label);

    expect(called(cmd).map((one) => one.args)).toEqual([args]);
    await waitFor(() => expect(select().value).toBe(value));
  });

  it("sends the folder back to the way of the one above, dropping its line", async () => {
    const above = { name: "Work", by: board };
    await drawn(ways({ chosen: [way({ by: { ...board, id: "shelf", name: "Shelf" }, above })] }));
    expect(options()[0]).toBe(fill("pluginFolderAs", "Work"));
    kept = ways();

    await userEvent.selectOptions(select(), fill("pluginFolderAs", "Work"));

    expect(called("plugin_folder_follow").map((one) => one.args)).toEqual([{ folder: "f1" }]);
    expect(called("plugin_folder_choose")).toHaveLength(0);
    await waitFor(() => expect(screen.queryByRole("combobox")).toBeNull());
  });

  it("tells in the line that the plugin of a folder is off", async () => {
    const free = [{ id: "f9", name: "Recipes" }];
    await drawn(ways({ offered: [], chosen: [way({ by: gone })], free }));

    expect(select().value).toBe("old");
    expect(options()).toEqual([t("pluginFolderTisty"), fill("pluginFolderOff", "Old")]);
    expect(screen.getByText(fill("pluginFolderAsleep", "Old"))).toBeTruthy();
    expect(screen.queryByRole("button", { name: t("pluginFolderChoose") })).toBeNull();
  });

  it("assigns a folder chosen from the menu to the plugin picked for it", async () => {
    await drawn(ways({ free: [{ id: "f9", name: "Recipes" }] }));
    kept = ways({ chosen: [way({ folder: "f9", name: "Recipes" })] });

    await userEvent.click(screen.getByRole("button", { name: t("pluginFolderChoose") }));
    await userEvent.click(await screen.findByRole("menuitem", { name: /Recipes/ }));
    expect(screen.queryByRole("searchbox")).toBeNull();
    await userEvent.click(screen.getByRole("menuitem", { name: "Shelf" }));

    expect(called("plugin_folder_choose").map((one) => one.args)).toEqual([
      { folder: "f9", plugin: "shelf" },
    ]);
    expect(await screen.findByRole("combobox", { name: "Recipes" })).toBeTruthy();
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("lets a long list of folders be searched", async () => {
    const free = Array.from({ length: 8 }, (_, at) => ({ id: `f${at}`, name: `Folder ${at}` }));
    await drawn(ways({ free }));

    await userEvent.click(screen.getByRole("button", { name: t("pluginFolderChoose") }));

    expect(await screen.findByRole("searchbox", { name: t("pluginFolderFind") })).toBeTruthy();
  });

  it("tells the card what went wrong and keeps the line as it was", async () => {
    const fail = vi.fn();
    await drawn(ways({ chosen: [way()] }), fail);
    const reads = called("plugin_folders").length;
    ipc.answer = (cmd) =>
      cmd === "plugin_folder_choose" ? Promise.reject({ code: "notAllowed" }) : rust(cmd);

    await userEvent.selectOptions(select(), "Shelf");

    await waitFor(() =>
      expect(fail).toHaveBeenCalledWith({ card: "pluginFolders", text: t("notAllowed") }),
    );
    expect(select().value).toBe("board");
    expect(called("plugin_folders")).toHaveLength(reads);
  });
});
