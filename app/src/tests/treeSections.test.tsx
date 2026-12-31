import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AGENTS_ICON, AGENTS_NAME, type AgentRow } from "../agentsSync";
import type { Filed, Folded, Papers } from "../core";
import { showAll } from "../hiding";
import { adopt } from "../locales";
import { readTrees } from "../plugins/calls/interface/trees";
import { setOpen } from "../plugins/kept/opened";
import Tree, { useFolds } from "../ui/Tree";
import { keeperPlugin, standingOf } from "./agentsHosted";

const ipc = vi.hoisted(() => ({ rows: [] as unknown[], trees: [] as unknown[] }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    if (["plugins_open", "officials_went", "plugin_captures", "plugin_runs"].includes(cmd))
      return Promise.resolve([]);
    if (cmd === "places_rules") {
      const open = { makes: ["doc"], pages: true, moves: true, copies: true };
      const shut = { makes: [], pages: false, moves: false, copies: false };
      return Promise.resolve({ plain: open, agents: open, ideas: shut, diary: shut });
    }
    if (cmd === "agents_rows") return Promise.resolve(ipc.rows);
    if (cmd === "plugin_trees") return Promise.resolve(ipc.trees);
    if (cmd === "plugin_kept") return Promise.resolve(null);
    if (cmd === "agents_state") {
      return Promise.resolve({
        folder: "A",
        held: 1,
        consented: true,
        allOn: true,
        assistants: [],
      });
    }
    if (cmd === "agents_tisty_skills") {
      return Promise.resolve({
        version: "1.50.0",
        on: false,
        leftover: [],
        skills: [],
        landing: [],
        plugged: [],
      });
    }
    return Promise.resolve([]);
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

const doc = (id: string, title: string, at: string): Filed => ({
  id,
  file: `f-${id}`,
  title,
  folder: at,
  archived: false,
  away: false,
});

const RULE = doc("r1", "Horario", "C");
const NOTE = doc("m1", "Apuntes", "C");
const GLOBAL_RULE = doc("g1", "Estilo", "G");

const PAPERS: Papers = {
  folders: [
    folder("A", AGENTS_NAME, null, { icon: AGENTS_ICON }),
    folder("G", "Global", "A"),
    folder("C", "Claude", "A", { holds: 2 }),
  ],
  docs: [RULE, NOTE, GLOBAL_RULE],
};

const row = (file: Filed, kind: AgentRow["kind"], level: string, label: string): AgentRow => ({
  file: file.file,
  everyone: level === "global",
  kind,
  level,
  name: `${kind}/${label}`,
  label,
  skill: null,
});

const HOSTED = keeperPlugin({
  sections: [
    { id: "rule", title: "Rules" },
    { id: "memory", title: "Memory" },
  ],
});

beforeEach(async () => {
  adopt("en");
  showAll();
  document.elementFromPoint = () => null;
  ipc.rows = [
    row(RULE, "rule", "claude", "Horario"),
    row(NOTE, "memory", "claude", "Apuntes"),
    row(GLOBAL_RULE, "rule", "global", "Estilo"),
  ];
  ipc.trees = standingOf([
    {
      kind: "folder",
      id: "C",
      rows: [
        { kind: "section", id: "rule", rows: [{ kind: "doc", id: RULE.file }] },
        { kind: "section", id: "memory", rows: [{ kind: "doc", id: NOTE.file }] },
      ],
    },
  ]);
  setOpen([HOSTED]);
  await act(() => readTrees());
});

afterEach(async () => {
  cleanup();
  ipc.trees = [];
  await readTrees();
  setOpen(null);
});

const opening = () => {
  for (let round = 0; round < 8; round += 1) {
    const shut = screen.queryAllByRole("button", { name: /^Open / });
    if (shut.length === 0) return;
    for (const one of shut) fireEvent.click(one);
  }
};

const shownTree = async (props: Partial<Parameters<typeof Tree>[0]> = {}) => {
  const view = render(<Tree papers={PAPERS} onOpen={vi.fn()} onFile={vi.fn()} {...props} />);
  await screen.findAllByRole("button", { name: /^Open |^Close / });
  opening();
  await screen.findByText("Horario");
  return view;
};

const heading = (key: string) =>
  document.querySelector(`button[aria-controls="holds-${key}"]`) as HTMLButtonElement;

describe("the sections a plugin puts in an assistant's folder", () => {
  it("collapses one section and keeps the other in view", async () => {
    await shownTree();
    fireEvent.click(heading("section:C:plugin:rule"));
    expect(screen.queryByText("Horario")).toBeNull();
    expect(screen.getByText("Apuntes")).toBeTruthy();
    fireEvent.click(heading("section:C:plugin:rule"));
    expect(screen.getByText("Horario")).toBeTruthy();
  });

  it("folds with the arrow keys from the heading", async () => {
    await shownTree();
    heading("section:C:plugin:rule").focus();
    fireEvent.keyDown(heading("section:C:plugin:rule"), { key: "ArrowLeft" });
    expect(screen.queryByText("Horario")).toBeNull();
    fireEvent.keyDown(heading("section:C:plugin:rule"), { key: "ArrowRight" });
    expect(screen.getByText("Horario")).toBeTruthy();
  });

  it("clears what was picked when a section is turned", async () => {
    const onPicked = vi.fn();
    await shownTree({ picked: new Set(["r1"]), onPicked });
    fireEvent.click(heading("section:C:plugin:rule"));
    expect(onPicked).toHaveBeenCalledWith([]);
  });
});

function Host({ shown, unfolded }: Readonly<{ shown: boolean; unfolded?: boolean }>) {
  const folds = useFolds();
  return shown ? (
    <Tree papers={PAPERS} onOpen={vi.fn()} onFile={vi.fn()} folds={folds} unfolded={unfolded} />
  ) : (
    <p>elsewhere</p>
  );
}

describe("where the folded sections are kept", () => {
  it("keeps a shut section shut when the tree goes away and comes back with the folds of its parent", async () => {
    const { rerender } = render(<Host shown />);
    await screen.findAllByRole("button", { name: /^Open / });
    opening();
    await screen.findByText("Horario");
    fireEvent.click(heading("section:C:plugin:rule"));
    expect(screen.queryByText("Horario")).toBeNull();

    rerender(<Host shown={false} />);
    expect(screen.queryByText("Apuntes")).toBeNull();
    rerender(<Host shown />);

    await screen.findByText("Apuntes");
    expect(screen.queryByText("Horario")).toBeNull();
    expect(heading("section:C:plugin:rule").getAttribute("aria-expanded")).toBe("false");
    expect(heading("section:C:plugin:memory").getAttribute("aria-expanded")).toBe("true");
  });

  it("forgets the sections when the tree keeps its own folds and is remounted", async () => {
    const first = await shownTree();
    fireEvent.click(heading("section:C:plugin:rule"));
    expect(screen.queryByText("Horario")).toBeNull();
    first.unmount();

    await shownTree();
    expect(heading("section:C:plugin:rule").getAttribute("aria-expanded")).toBe("true");
  });

  it("shows every section open while the tree is unfolded, whatever was shut", async () => {
    const { rerender } = render(<Host shown />);
    await screen.findAllByRole("button", { name: /^Open / });
    opening();
    await screen.findByText("Horario");
    fireEvent.click(heading("section:C:plugin:rule"));
    expect(screen.queryByText("Horario")).toBeNull();

    rerender(<Host shown unfolded />);
    await waitFor(() => expect(screen.getByText("Horario")).toBeTruthy());
    expect(heading("section:C:plugin:rule").getAttribute("aria-expanded")).toBe("true");

    rerender(<Host shown />);
    await waitFor(() => expect(screen.queryByText("Horario")).toBeNull());
  });
});
