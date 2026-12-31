import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AGENTS_ICON, AGENTS_NAME, type AgentRow } from "../agentsSync";
import type { Kept } from "../api/pluginKeeping";
import type { Filed, Folded, Papers } from "../core";
import { folderChoices, type Hands, hereChoices } from "../docMenus";
import { showAll } from "../hiding";
import { adopt } from "../locales";
import { readTrees } from "../plugins/calls/interface/trees";
import { setOpen } from "../plugins/kept/opened";
import { readWaiting } from "../plugins/running/waiting";
import { painted } from "../ui/Hue";
import Tree from "../ui/Tree";
import { keeperPlugin, standingOf } from "./agentsHosted";
import { askedFor, keptStopped } from "./carriedOpen";

const ipc = vi.hoisted(() => ({
  rows: [] as unknown[],
  trees: [] as unknown[],
  calls: [] as string[],
  waits: null as Kept | null,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    ipc.calls.push(cmd);
    if (cmd === "agents_rows") return Promise.resolve(ipc.rows);
    if (cmd === "plugins_listed")
      return Promise.resolve({ plugins: ipc.waits ? [ipc.waits.row] : [], community: true });
    if (cmd === "plugins_paused") return Promise.resolve([ipc.waits?.paused]);
    if (cmd === "plugin_kept") return Promise.resolve(ipc.waits);
    if (cmd === "plugin_trees") return Promise.resolve(ipc.trees);
    if (cmd === "agents_state") {
      return Promise.resolve({
        folder: "A",
        held: 4,
        consented: true,
        allOn: true,
        assistants: [{ id: "claude", name: "Claude", on: true }],
      });
    }
    return Promise.resolve(null);
  },
}));

const folder = (
  id: string,
  name: string,
  parent: string | null,
  more: Partial<Folded> = {},
): Folded => ({
  id,
  name,
  parent,
  icon: null,
  color: null,
  holds: 0,
  archived: false,
  away: false,
  ...more,
});

const doc = (id: string, title: string): Filed => ({
  id,
  file: `f-${id}`,
  title,
  folder: "C",
  archived: false,
  away: false,
});

const ROOT = folder("A", AGENTS_NAME, null, { icon: AGENTS_ICON, color: "teal" });
const CLAUDE = folder("C", "Claude", "A", { holds: 4 });
const PLAIN = folder("W", "work", null, { color: "teal" });
const DOCS = [
  doc("r1", "claude · rules/hours.md"),
  doc("s1", "claude · pr/SKILL.md"),
  doc("s2", "claude · pr/run.md"),
  doc("m1", "claude · MEMORY.md"),
];
const PAPERS: Papers = { folders: [ROOT, CLAUDE, PLAIN], docs: DOCS };

const row = (id: string, kind: AgentRow["kind"], name: string): AgentRow => ({
  file: `f-${id}`,
  everyone: false,
  kind,
  level: "claude",
  name,
  label: `label of ${id}`,
  skill: kind === "skill" ? "pr" : null,
});

beforeEach(() => {
  adopt("en");
  showAll();
  ipc.calls = [];
  ipc.trees = [];
  ipc.rows = [
    row("r1", "rule", "rules/hours.md"),
    row("s1", "skill", "pr/SKILL.md"),
    row("s2", "skill", "pr/run.md"),
    row("m1", "memory", "MEMORY.md"),
  ];
  setOpen([]);
});

afterEach(async () => {
  cleanup();
  ipc.trees = [];
  await readTrees();
  ipc.waits = null;
  await readWaiting();
  setOpen(null);
});

const drawn = async () => {
  render(<Tree papers={PAPERS} unfolded onOpen={vi.fn()} onFile={vi.fn()} />);
  await act(() => new Promise((soon) => setTimeout(soon, 0)));
};

const markIn = (name: string) =>
  screen.getByRole("button", { name: `Open ${name}` }).querySelector("[class*=text-]")?.className;

describe("AGENTS while the plugin that drew it is paused", () => {
  beforeEach(async () => {
    const granted = [askedFor("ui.trees")];
    ipc.waits = {
      ...keptStopped("agents", { official: true, stopped: false, granted }),
      paused: { id: "agents", version: "2.0.0" },
    };
    await readWaiting();
  });

  it("wears the mark on its own row alone, which says so by name", async () => {
    await drawn();
    const marks = [...document.querySelectorAll("[data-paused]")];
    expect(marks.map((one) => one.closest("[data-row]")?.getAttribute("data-row"))).toEqual(["A"]);
    expect(screen.getByRole("button", { name: "Agents, paused" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Claude" })).toBeTruthy();
  });

  it("wears none while another plugin keeps the folder", async () => {
    setOpen([keeperPlugin()]);
    await drawn();
    expect(document.querySelector("[data-paused]")).toBeNull();
    expect(screen.queryByRole("button", { name: "Agents, paused" })).toBeNull();
  });
});

describe("AGENTS with no plugin", () => {
  it("is drawn like any other folder, its documents by title and in no section", async () => {
    await drawn();
    const inside = document.getElementById("holds-C") as HTMLElement;
    expect([...inside.querySelectorAll("[data-row]")].map((one) => one.textContent)).toEqual(
      DOCS.map((one) => one.title),
    );
    expect(document.querySelector("[data-skill]")).toBeNull();
    expect(document.querySelector('[aria-controls^="holds-section:"]')).toBeNull();
    expect(screen.getByRole("button", { name: "Agents" })).toBeTruthy();
  });

  it("wears no colour of its own, only the one of its folder", async () => {
    render(<Tree papers={PAPERS} onOpen={vi.fn()} onFile={vi.fn()} />);
    await act(() => new Promise((soon) => setTimeout(soon, 0)));
    expect(markIn("Agents")).toContain(painted("teal"));
    expect(markIn("Agents")).toBe(markIn("work"));
  });

  it.each([
    ["a document of one of its folders is dragged to another", "C", true],
    ["a document from outside is not dragged in", "W", false],
  ])("lets it be so: %s", async (_, from, taken) => {
    const codex = folder("X", "Codex", "A", { holds: 1 });
    const moved = { ...doc("z1", "a note"), folder: from };
    const onFile = vi.fn();
    render(
      <Tree
        papers={{ folders: [ROOT, CLAUDE, codex, PLAIN], docs: [moved] }}
        unfolded
        onOpen={vi.fn()}
        onFile={onFile}
      />,
    );
    await act(() => new Promise((soon) => setTimeout(soon, 0)));
    const target = document.querySelector('[data-drop="X"]') as HTMLElement;
    target.getBoundingClientRect = () => ({ top: 0, height: 90 }) as DOMRect;
    document.elementFromPoint = () => target;

    fireEvent.pointerDown(document.querySelector('[data-row="z1"]') as HTMLElement, {
      button: 0,
      clientX: 5,
      clientY: 5,
    });
    fireEvent.pointerMove(window, { clientX: 5, clientY: 45 });
    fireEvent.pointerUp(window, { clientX: 5, clientY: 45 });

    if (taken) expect(onFile).toHaveBeenCalledWith("z1", "X", undefined);
    else expect(onFile).not.toHaveBeenCalled();
  });

  it("has no sync entry in any of its menus", () => {
    const hands = { papers: PAPERS } as unknown as Hands;
    const keys = (all: readonly { key: string }[]) => all.map((one) => one.key);
    for (const stage of ["syncs", "brought"] as const) {
      expect(keys(folderChoices(ROOT, hands, stage))).toEqual(["hide"]);
      expect(keys(folderChoices(CLAUDE, hands, stage))).toEqual(["hide", "drop"]);
    }
    expect(keys(hereChoices(hands, "C"))).toEqual(keys(hereChoices(hands)));
  });
});

describe("AGENTS drawn by a plugin", () => {
  it("wears the hue its keeper gives, over the one of the folder", async () => {
    setOpen([keeperPlugin({ folder: { title: "Helpers", hue: "purple" } })]);
    render(<Tree papers={PAPERS} onOpen={vi.fn()} onFile={vi.fn()} />);
    await act(() => new Promise((soon) => setTimeout(soon, 0)));
    expect(markIn("Helpers")).toContain(painted("purple"));
    expect(markIn("Helpers")).not.toContain(painted("teal"));
  });

  it("keeps a skill as one row that folds its files", async () => {
    ipc.trees = standingOf([
      {
        kind: "folder",
        id: "C",
        rows: [
          {
            kind: "group",
            name: "pr",
            rows: [
              { kind: "doc", id: "f-s1" },
              { kind: "doc", id: "f-s2" },
            ],
          },
        ],
      },
    ]);
    setOpen([keeperPlugin()]);
    await act(() => readTrees());
    render(<Tree papers={PAPERS} onOpen={vi.fn()} onFile={vi.fn()} />);
    fireEvent.click(await screen.findByRole("button", { name: "Open Agents" }));
    fireEvent.click(screen.getByRole("button", { name: "Open Claude" }));

    const skill = await screen.findByRole("button", { name: "pr, 2 files" });
    expect(skill.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByRole("button", { name: "run.md" })).toBeNull();
    fireEvent.click(skill);
    expect(screen.getByRole("button", { name: "run.md" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "SKILL.md" })).toBeTruthy();
  });
});
