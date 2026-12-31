import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import App from "../App";
import type { OpenPlugin } from "../api/pluginOpened";
import { dragTo, sideWidth, unwiden, WIDEST } from "../breadth";
import type { Snapshot, Task } from "../core";
import { opens } from "../plugins/running/opening";

vi.mock("../featureFlags", async (real) => ({ ...(await real()), PLUGIN_API_NEXT: true }));

/// Yesterday, not a date written down: a day owed has to stay owed whenever this is run.
const yesterday = new Date(Date.now() - 24 * 60 * 60 * 1000).toISOString().slice(0, 10);

const ipc = vi.hoisted(() => ({
  answer: (_cmd: string, _args: Record<string, unknown>): Promise<unknown> => Promise.resolve(null),
}));

const viewer = vi.hoisted(() => ({
  held: {
    id: "viewer",
    name: "Viewer",
    version: "1.0.0",
    hears: [],
    off: [],
    contributes: {
      commands: [],
      views: [{ id: "main", title: "Main", icon: "puzzle", entry: "ui/view.html" }],
      bars: [],
      blocks: [],
    },
    granted: ["ui.views", "ui.open"],
    speaksNext: true,
  } as unknown as OpenPlugin,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => {
    if (cmd === "plugins_open") return Promise.resolve([viewer.held]);
    if (cmd === "plugin_sees") return Promise.resolve({ by: {} });
    if (["officials_went", "plugin_captures", "plugin_runs"].includes(cmd))
      return Promise.resolve([]);
    return ipc.answer(cmd, args ?? {});
  },
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: () => Promise.resolve(null),
  save: () => Promise.resolve(null),
  ask: () => Promise.resolve(true),
}));

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: () => Promise.resolve(() => {}) }),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    minimize: () => Promise.resolve(),
    toggleMaximize: () => Promise.resolve(),
    close: () => Promise.resolve(),
  }),
}));

const report: Task = {
  id: "01A",
  title: "write the report",
  status: "open",
  priority: "do",
  order: "a0",
  steps: [],
  log: [],
  volume: {},
} as unknown as Task;

let tasks: Task[];

const shot = (): Snapshot =>
  ({
    tasks: tasks.filter((one) => one.status === "open"),
    lists: [],
    tags: [],
    counts: {},
    locale: "en",
  }) as unknown as Snapshot;

beforeEach(() => {
  localStorage.clear();
  tasks = structuredClone([report]);
  ipc.answer = (cmd, args) => {
    const held = tasks.find((one) => one.id === args.id);
    switch (cmd) {
      case "settle_in":
        return Promise.resolve({ ran: false, brought: false, agrees: true });
      case "docs":
        return Promise.resolve({ folders: [], docs: [] });
      case "sync_state":
        return Promise.resolve({ asked: true });
      case "snapshot":
        return Promise.resolve(shot());
      case "task_story":
        return Promise.resolve({ id: String(args.id ?? ""), pages: [] });
      case "read":
        return Promise.resolve({ title: String(args.text ?? ""), tags: [], spans: [], offers: [] });
      case "owed":
        return Promise.resolve([yesterday]);
      case "docs_with_task":
        return Promise.resolve([]);
      default:
        return Promise.resolve(held);
    }
  };
});

Object.defineProperty(window, "innerWidth", { configurable: true, writable: true, value: 1200 });

afterEach(() => {
  cleanup();
  act(() => unwiden());
});

const list = () => document.querySelector('[class*="transition-[padding]"]') as HTMLElement;
const panel = () => document.querySelector(".side-task") as HTMLElement;
const pressed = { claim: async () => () => true } as unknown as Parameters<typeof opens>[2];

const taskOpen = async () => {
  render(<App />);
  await userEvent.click(await screen.findByText("write the report"));
  await screen.findByRole("textbox", { name: "Title" });
};

it("leaves the list in sight beside an open task, however wide the sidebar is, with no view beside", async () => {
  act(() => dragTo(WIDEST));
  expect(sideWidth({ width: WIDEST, folded: false }, false)).toBe(480);

  await taskOpen();

  expect(list().className).not.toContain("@max-");
  expect(panel().className).not.toContain("@max-");
});

it("gives the middle to the open task while a view stands beside and it does not fit with its list", async () => {
  await taskOpen();
  const drawn = panel();

  await act(async () => {
    await opens("viewer", () => true, pressed)["ui.open"].run({
      kind: "view",
      id: "main",
      beside: true,
    });
  });

  expect(document.querySelector("[data-companion]")).toBeTruthy();
  expect(list().className).toContain("@max-[883px]:invisible");
  expect(panel().className).toContain("@max-[883px]:left-3");
  expect(panel()).toBe(drawn);
});
