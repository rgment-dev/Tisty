import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import type { OpenPlugin } from "../api/pluginOpened";
import type { Snapshot } from "../core";
import { t } from "../locales";
import { setOpen } from "../plugins/kept/opened";
import { OPENS_WITHIN_MS } from "../plugins/running/PluginStage";
import { tellWent } from "../plugins/running/went";
import { QUIET_WAIT_MS } from "../plugins/running/whereabouts";

Object.defineProperty(window, "innerWidth", { configurable: true, value: 1440 });

type Listed = { done: (open: OpenPlugin[]) => void; fail: () => void };
const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  listing: [] as unknown[],
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => {
    ipc.calls.push({ cmd, args: args ?? {} });
    return answer(cmd);
  },
  convertFileSrc: (path: string) => `asset://localhost/${path}`,
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: () => Promise.resolve(() => {}),
  emit: () => Promise.resolve(),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: () => Promise.resolve(null),
  save: () => Promise.resolve(null),
  ask: () => Promise.resolve(true),
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: () => Promise.resolve() }));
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

const shot: Snapshot = {
  tasks: [
    {
      id: "01A",
      title: "buy bread",
      status: "open",
      priority: "unset",
      order: "a0",
      steps: [],
      log: [],
      volume: {},
    },
  ],
  total: 1,
  soonest: {},
  ahead: [],
  routines: [],
  lists: [],
  tags: [],
  counts: {},
  locale: "en",
  agents: {},
};

const brain: OpenPlugin = {
  id: "brainsty",
  name: "Brainsty",
  contributes: {
    commands: [],
    views: [
      {
        id: "brainsty",
        title: "Brainsty",
        icon: "map",
        entry: "index.html",
        header: "own",
        ahead: [{ method: "links.getNetwork" }],
        opening: "until-asked",
      },
    ],
    bars: [],
    blocks: [],
  },
  granted: ["ui.views", "links.read"],
};

function answer(cmd: string): Promise<unknown> {
  switch (cmd) {
    case "plugins_open":
      return new Promise((done, refuse) =>
        ipc.listing.push({ done, fail: () => refuse(new Error("unreadable")) }),
      );
    case "officials_went":
      return Promise.resolve([]);
    case "settle_in":
      return Promise.resolve({ ran: false, brought: false, agrees: true });
    case "docs":
      return Promise.resolve({ folders: [], docs: [] });
    case "sync_state":
      return Promise.resolve({ asked: true });
    case "snapshot":
      return Promise.resolve(shot);
    case "settings":
      return Promise.resolve({ quiet: [], holds: {}, shares: false, onlySharedAbove: 0 });
    case "owed":
    case "plugin_runs":
    case "help_pages":
      return Promise.resolve([]);
    case "plugin_kept":
      return Promise.reject({ code: "gone" });
    case "help_reference_here":
    case "help_reference":
      return Promise.resolve("");
    default:
      return Promise.resolve(null);
  }
}

const listing = () => ipc.listing as Listed[];
const readings = () =>
  ipc.calls.filter(({ args }) => args.method === "links.getNetwork").map(({ cmd }) => cmd);
const frames = () => document.querySelectorAll("iframe").length;
const loads = (open: OpenPlugin[]) =>
  act(async () => {
    for (const one of listing()) one.done(open);
  });

const row = () => screen.queryByRole("button", { name: "Brainsty" });
const started = async () => {
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  render(<App />);
  await screen.findByText("buy bread");
  return user;
};
const opened = async () => {
  const user = await started();
  await loads([brain]);
  await user.click(screen.getByRole("button", { name: "Brainsty" }));
  return user;
};

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  localStorage.clear();
  ipc.calls = [];
  ipc.listing = [];
  setOpen(null);
});
afterEach(() => {
  vi.useRealTimers();
  setOpen(null);
  tellWent([]);
});

describe("Brainsty's view", () => {
  it("has no row until the plugin that brings it is open", async () => {
    await started();
    expect(row()).toBeNull();

    await loads([brain]);

    expect(row()).toBeTruthy();
  });

  it("opens alone, reading the network once", async () => {
    await opened();

    expect(frames()).toBe(1);
    expect(readings()).toEqual(["plugin_call"]);
  });

  it("keeps the title and the notice while the plugin's page loads, and lets go of a page that never asks", async () => {
    await opened();

    expect(screen.getByRole("heading", { name: "Brainsty" })).toBeTruthy();
    await act(() => vi.advanceTimersByTimeAsync(QUIET_WAIT_MS));
    expect(screen.getByText(t("viewOpening"))).toBeTruthy();

    await act(() => vi.advanceTimersByTimeAsync(OPENS_WITHIN_MS));

    expect(screen.queryByText(t("viewOpening"))).toBeNull();
    expect(frames()).toBe(1);
  });

  it("draws the wait over the plugin's page only when it is long enough to be noticed", async () => {
    await started();
    await loads([brain]);
    vi.useFakeTimers({ shouldAdvanceTime: false });
    act(() => screen.getByRole("button", { name: "Brainsty" }).click());
    expect(screen.getByRole("heading", { name: "Brainsty" })).toBeTruthy();

    await act(() => vi.advanceTimersByTimeAsync(QUIET_WAIT_MS - 1));
    expect(screen.queryByText(t("viewOpening"))).toBeNull();
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(screen.getByText(t("viewOpening"))).toBeTruthy();
  });

  it("goes back to the tasks when its plugin is turned off while in front", async () => {
    await opened();
    expect(frames()).toBe(1);

    await act(async () => {
      tellWent(["brainsty"]);
      setOpen([]);
    });

    expect(await screen.findByText("buy bread")).toBeTruthy();
    expect(row()).toBeNull();
    expect(frames()).toBe(0);
    expect(readings()).toEqual(["plugin_call"]);
  });

  it("is left with Escape pressed anywhere in the window but in a field", async () => {
    const user = await opened();
    expect(frames()).toBe(1);

    await user.click(screen.getAllByRole("textbox")[0]);
    await user.keyboard("{Escape}");
    expect(frames()).toBe(1);

    screen.getByRole("button", { name: "Brainsty" }).focus();
    await user.keyboard("{Escape}");
    expect(await screen.findByText("buy bread")).toBeTruthy();
    expect(frames()).toBe(0);
  });
});
