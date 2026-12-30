import { beforeEach, describe, expect, it, vi } from "vitest";
import type { FolderHere, FolderWay, Shower } from "../api/pluginFolders";
import type { Folded, Papers } from "../core";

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

import { folderChoices, type Hands } from "../docMenus";
import { adopt, fill, t } from "../locales";
import type { Choice } from "../ui/Menu";

const folder = { id: "f1", name: "Casa", away: false, archived: false } as unknown as Folded;
const agentsRoot = {
  id: "a1",
  name: "AGENTS",
  icon: "robot",
  parent: null,
  away: false,
} as unknown as Folded;
const agentsClaude = { ...agentsRoot, id: "a2", name: "Claude", icon: null, parent: "a1" };
const papers = { folders: [folder, agentsRoot, agentsClaude], docs: [] } as unknown as Papers;

const hands = () => {
  const h = { papers, fail: vi.fn(), failWith: vi.fn() };
  return h as typeof h & Hands;
};

const offered = [
  { id: "board", name: "Board" },
  { id: "shelf", name: "Shelf" },
];
const board: Shower = { id: "board", name: "Board", asleep: false };
const gone: Shower = { id: "old", name: "Old", asleep: true };

const here = (way: Partial<FolderWay> = {}, offers = offered): FolderHere => ({
  offered: offers,
  way: { folder: "f1", name: "Casa", own: false, ...way },
});
const above = { name: "Work", by: board };

const rowIn = (choices: Choice[]) => choices.find((one) => one.key === "seenWith");
const menu = (shown: FolderHere | null, h = hands(), of: Folded = folder) =>
  folderChoices(of, h, null, shown);
const inside = (shown: FolderHere, h = hands()) => rowIn(menu(shown, h))?.into?.choices ?? [];
const pick = (choices: Choice[], key: string) => {
  const one = choices.find((choice) => choice.key === key);
  if (!one) throw new Error(`no ${key}`);
  return one;
};
const marked = (choices: Choice[]) => choices.filter((one) => one.on).map((one) => one.key);
const sent = () => ipc.calls.map((one) => one.cmd);
const flush = () => new Promise((ready) => setTimeout(ready, 0));

beforeEach(() => {
  adopt("en");
  ipc.calls = [];
  ipc.answer = () => Promise.resolve(null);
});

describe("the «See with» row of a folder's menu", () => {
  it("is absent when nothing was asked or nobody can show a folder", () => {
    expect(rowIn(folderChoices(folder, hands()))).toBeUndefined();
    expect(rowIn(menu(null))).toBeUndefined();
    expect(rowIn(menu(here({}, [])))).toBeUndefined();
  });

  it("offers Tisty and each plugin, with Tisty marked on a folder nobody said anything of", () => {
    const row = rowIn(menu(here()));

    expect(row?.label).toBe(t("pluginFolderWith"));
    expect(row?.into?.choices.map((one) => one.label)).toEqual([
      t("pluginFolderTisty"),
      "Board",
      "Shelf",
    ]);
    expect(marked(row?.into?.choices ?? [])).toEqual(["tisty"]);
  });

  it.each([
    ["nothing is said of it", here(), "tisty"],
    ["it has a plugin of its own", here({ own: true, by: board }), "plugin:board"],
    ["it follows the folder above", here({ by: board, above }), "above"],
    ["Tisty is said of it inside an assigned one", here({ own: true, above }), "tisty"],
    ["its own plugin is off", here({ own: true, by: gone }), "plugin:old"],
  ])("marks exactly one when %s", (_when, shown, key) => {
    expect(marked(inside(shown))).toEqual([key]);
  });

  it("starts with the way of the folder above, naming who shows it", () => {
    const [first] = inside(here({ by: board, above }));

    expect(first.key).toBe("above");
    expect(first.label).toBe(fill("pluginFolderAs", "Work"));
    expect(first.mark).toBe("Board");
  });

  it("shows a plugin of its own that is off, and says why when picked instead of calling", async () => {
    const h = hands();
    const off = pick(inside(here({ own: true, by: gone }), h), "plugin:old");

    expect(off.label).toBe(fill("pluginFolderOff", "Old"));
    off.onPick?.();
    await flush();

    expect(h.failWith).toHaveBeenCalledWith(fill("pluginFolderAsleep", "Old"));
    expect(sent()).toEqual([]);
  });

  it("says why on an archived folder instead of opening", async () => {
    const h = hands();
    const row = rowIn(menu(here(), h, { ...folder, away: true }));

    expect(row?.into).toBeUndefined();
    expect(row?.hint).toBe(t("inArchiveSaid"));
    row?.onPick?.();
    await flush();

    expect(h.failWith).toHaveBeenCalledWith(t("inArchiveSaid"));
    expect(sent()).toEqual([]);
  });

  it.each([
    ["the Agents folder", agentsRoot],
    ["a folder inside Agents", agentsClaude],
  ])("never appears on %s", (_which, one) => {
    const shown = here({ folder: one.id });

    expect(rowIn(menu(shown))).toBeDefined();
    expect(rowIn(menu(shown, hands(), one as Folded))).toBeUndefined();
  });
});

describe("picking who shows a folder", () => {
  it.each([
    ["a plugin", "plugin:shelf", "plugin_folder_choose", { folder: "f1", plugin: "shelf" }],
    ["Tisty", "tisty", "plugin_folder_choose", { folder: "f1", plugin: null }],
    ["the way above", "above", "plugin_folder_follow", { folder: "f1" }],
  ])("tells Rust of %s and reads the folders again", async (_what, key, cmd, args) => {
    pick(inside(here({ by: board, above })), key).onPick?.();
    await flush();

    expect(ipc.calls.map((one) => [one.cmd, one.args])).toEqual([
      [cmd, args],
      ["plugin_folders", undefined],
    ]);
  });

  it("hands a refusal to the person and reads nothing again", async () => {
    const h = hands();
    const refusal = { code: "notAllowed" };
    ipc.answer = () => Promise.reject(refusal);

    pick(inside(here(), h), "plugin:board").onPick?.();
    await flush();

    expect(h.fail).toHaveBeenCalledWith(refusal);
    expect(sent()).toEqual(["plugin_folder_choose"]);
  });
});
