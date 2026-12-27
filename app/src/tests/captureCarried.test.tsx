import { act, fireEvent, render, screen, within } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import type { Snapshot, Task } from "../core";
import Quick from "../Quick";
import QuickLine from "../ui/QuickLine";
import TaskMaking from "../ui/TaskMaking";

Object.defineProperty(window, "innerWidth", { configurable: true, value: 1440 });

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  refuses: false,
  waiting: [] as string[],
  taken: { made: 0, missed: 0 },
}));
const bus = vi.hoisted(() => ({
  heard: new Map<string, Set<(said: { payload: unknown }) => void>>(),
}));

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("./opened")).opening((cmd: string, args?: Record<string, unknown>) => {
    ipc.calls.push({ cmd, args: args ?? {} });
    switch (cmd) {
      case "settle_in":
        return Promise.resolve({ ran: false, brought: false, agrees: true });
      case "docs":
        return Promise.resolve({ folders: [], docs: [] });
      case "sync_state":
        return Promise.resolve({ asked: true, mode: "folder", chosen: "D:/Shared" });
      case "sync_now":
        return Promise.resolve({ carried: "went", undecided: [] });
      case "folder_astir":
        return Promise.resolve("still");
      case "snapshot":
        return Promise.resolve(shot());
      case "capture_known":
        return Promise.resolve({ lists: [], tags: [] });
      case "read":
        return Promise.resolve({ title: String(args?.text), tags: [], spans: [], offers: [] });
      case "capture":
        return ipc.refuses
          ? Promise.reject({ code: "untitled" })
          : Promise.resolve(task("01N", String(args?.text)));
      case "complete":
        return Promise.resolve({ ...task("01Z", "water the garden"), status: "done" });
      case "ics_waiting":
        return Promise.resolve(ipc.waiting.splice(0));
      case "ics_read":
        return Promise.resolve({
          found: [
            { at: 0, takeable: true, title: "dentist", odd: [], done: false, already: false },
          ],
          invitation: false,
          stamp: "one",
        });
      case "ics_take":
        return Promise.resolve(ipc.taken);
      case "plugins_open":
      case "officials_went":
      case "plugin_captures":
      case "plugin_runs":
        return Promise.resolve([]);
      default:
        return Promise.resolve(null);
    }
  }),
}));
// What one window says reaches every window, the one that said it included.
vi.mock("@tauri-apps/api/event", () => ({
  listen: (named: string, fn: (said: { payload: unknown }) => void) => {
    const all = bus.heard.get(named) ?? new Set();
    bus.heard.set(named, all.add(fn));
    return Promise.resolve(() => all.delete(fn));
  },
  emit: (named: string, payload: unknown = null) => {
    for (const fn of bus.heard.get(named) ?? []) fn({ payload });
    return Promise.resolve();
  },
}));
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: () => Promise.resolve(() => {}) }),
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    minimize: () => Promise.resolve(),
    toggleMaximize: () => Promise.resolve(),
    close: () => Promise.resolve(),
    hide: () => Promise.resolve(),
    onFocusChanged: () => Promise.resolve(() => {}),
  }),
}));

const task = (id: string, title: string): Task => ({
  id,
  title,
  status: "open",
  priority: "unset",
  order: id,
  steps: [],
  log: [],
  volume: {},
});

const shot = (): Snapshot => ({
  tasks: [task("01Z", "water the garden")],
  total: 1,
  soonest: {},
  ahead: [],
  routines: [],
  lists: [],
  tags: [],
  counts: {},
  locale: "en",
  agents: {},
});

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const asked = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);
const pushes = () => asked("sync_now").filter(({ args }) => args.way === "push");

const opened = async (beside: ReactNode = null) => {
  render(
    <>
      <App />
      <div data-testid="beside">{beside}</div>
    </>,
  );
  // The quick capture is opened by its key, as the person does it.
  act(() => {
    for (const fn of bus.heard.get("sow") ?? []) fn({ payload: null });
  });
  await pass(5000);
  ipc.calls = [];
};

const written = async (field: HTMLElement) => {
  fireEvent.change(field, { target: { value: "buy milk" } });
  await pass(300);
  const form = field.closest("form");
  if (form) fireEvent.submit(form);
  else fireEvent.keyDown(field, { key: "Enter" });
  await pass(0);
  expect(asked("capture")).toHaveLength(1);
};

const inTheList = () =>
  within(document.querySelector<HTMLElement>(".beaver-over") as HTMLElement).getByRole("textbox");
const beside = () => within(screen.getByTestId("beside")).getByRole("textbox");

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: false });
  localStorage.clear();
  bus.heard.clear();
  ipc.calls = [];
  ipc.refuses = false;
  ipc.waiting = [];
});

afterEach(() => {
  vi.useRealTimers();
});

const WAYS: [string, ReactNode, () => HTMLElement][] = [
  ["the list", null, inTheList],
  ["the quick line", <QuickLine key="line" />, beside],
  [
    "a page",
    <TaskMaking key="page" born={{ doc: "a-0001" }} onMaking={() => {}} onMade={() => {}} />,
    beside,
  ],
  ["the quick capture", <Quick key="quick" />, beside],
];

describe("a task just made is carried to the other computers", () => {
  it.each(WAYS)("once, seconds after it is written in %s", async (_, ui, field) => {
    await opened(ui);

    await written(field());
    expect(pushes()).toHaveLength(0);

    await pass(4000);
    expect(pushes()).toHaveLength(1);

    await pass(60_000);
    expect(pushes()).toHaveLength(1);
  });

  it.each(WAYS)("only if it was kept, when %s is refused", async (_, ui, field) => {
    await opened(ui);
    ipc.refuses = true;

    await written(field());
    await pass(60_000);

    expect(pushes()).toHaveLength(0);
  });

  it.each([
    ["once, when a calendar brings some", { made: 2, missed: 1 }, 1],
    ["not at all, when a calendar brings none", { made: 0, missed: 1 }, 0],
  ])("%s", async (_, taken, rounds) => {
    await opened();
    ipc.waiting = ["D:/visits.ics"];
    ipc.taken = taken;
    act(() => {
      for (const fn of bus.heard.get("calendar") ?? []) fn({ payload: null });
    });
    await pass(0);

    fireEvent.click(screen.getByRole("button", { name: "Create tasks (1)" }));
    await pass(60_000);

    expect(asked("ics_take")).toHaveLength(1);
    expect(pushes()).toHaveLength(rounds);
  });

  it("as a change to a task already was, once", async () => {
    await opened();

    fireEvent.click(screen.getByRole("button", { name: "Complete water the garden" }));
    await pass(60_000);

    expect(pushes()).toHaveLength(1);
  });
});
