import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

type Method = { run: (args: unknown) => Promise<unknown> };
const mounts: {
  plugin: { id: string; near?: string; beside?: () => string | undefined };
  methods: Record<string, Method>;
  frame: HTMLIFrameElement;
  call: ReturnType<typeof vi.fn>;
  loaded: boolean;
}[] = [];

vi.mock("../plugins/running/frame", async (original) => {
  const real = await original<typeof import("../plugins/running/frame")>();
  return {
    ...real,
    mountPlugin: vi.fn(
      (
        into: HTMLElement,
        plugin: (typeof mounts)[number]["plugin"],
        wiring: Pick<(typeof mounts)[number], "methods">,
      ) => {
        const frame = document.createElement("iframe");
        into.append(frame);
        const call = vi.fn().mockResolvedValue(null);
        const one = { plugin, ...wiring, frame, call, loaded: false };
        mounts.push(one);
        const stop = vi.fn(() => frame.remove());
        return {
          frame,
          bridge: { call, stop, stopped: false },
          get loaded() {
            return one.loaded;
          },
          stop,
        };
      },
    ),
  };
});
vi.mock("../api/app", () => ({ copied: vi.fn(async () => undefined) }));
const pluginSees = vi.fn();
vi.mock("../api/plugins", () => ({
  callToken: () => "one",
  pluginCall: vi.fn().mockResolvedValue({}),
  pluginCancel: vi.fn().mockResolvedValue(undefined),
  pluginSees: (...asked: unknown[]) => pluginSees(...asked),
}));
vi.mock("../api/pluginKeeping", () => ({ pluginConfigure: vi.fn() }));

import { setOpen } from "../plugins/kept/opened";
import { VIEW_CHANGED } from "../plugins/running/nearTold";
import PluginStage from "../plugins/running/PluginStage";

const viewer: OpenPlugin = {
  id: "viewer",
  name: "Viewer",
  contributes: {
    commands: [],
    views: [{ id: "main", title: "Main", icon: "puzzle", entry: "ui/view.html" }],
    bars: [],
    blocks: [],
  },
  granted: ["ui.views"],
};

const readable = async (_at: string, id: string) => ({
  by: id.startsWith("secret") ? {} : { viewer: null },
});

beforeEach(() => {
  mounts.length = 0;
  pluginSees.mockReset().mockImplementation(readable);
  setOpen([viewer]);
});
afterEach(() => {
  cleanup();
  setOpen(null);
});

const only = () => mounts[0];
const settle = () => act(async () => {});

const loads = () => {
  const said = only().plugin.beside?.();
  only().loaded = true;
  return said;
};

const stands = async (near?: string, onGone = vi.fn()) => {
  const shown = render(
    <PluginStage plugin="viewer" view="main" near={near} beside onGone={onGone} />,
  );
  await settle();
  const goes = async (to?: string) => {
    shown.rerender(<PluginStage plugin="viewer" view="main" near={to} beside onGone={onGone} />);
    await settle();
  };
  return { ...shown, goes, onGone };
};

const told = () => only().call.mock.calls;
const change = (near?: string) => [
  VIEW_CHANGED,
  near === undefined ? {} : { near },
  expect.any(Number),
];

describe("a view that stands beside", () => {
  it("keeps its frame from one document to another and is told of the new one once", async () => {
    const { goes } = await stands("a");
    expect(loads()).toBe("a");

    await goes("b");

    expect(mounts).toHaveLength(1);
    expect(told()).toEqual([change("b")]);
  });

  it("is told nothing when the person stays on the same one", async () => {
    const { goes } = await stands("a");
    loads();

    await goes("a");

    expect(told()).toEqual([]);
  });

  it("is told nothing when the person is back on the same one before the next was answered", async () => {
    const waiting: (() => void)[] = [];
    pluginSees.mockImplementation((_at: string, id: string) =>
      id === "b"
        ? new Promise((done) => waiting.push(() => done({ by: { viewer: null } })))
        : Promise.resolve({ by: { viewer: null } }),
    );
    const { goes } = await stands("a");
    loads();

    await goes("b");
    await goes("a");
    await act(async () => {
      for (const answer of waiting) answer();
    });

    expect(mounts).toHaveLength(1);
    expect(told()).toEqual([]);
  });

  it("is told an empty change when nothing is open any more", async () => {
    const { goes } = await stands("a");
    loads();

    await goes(undefined);

    expect(mounts).toHaveLength(1);
    expect(told()).toEqual([change()]);
  });

  it("is told an empty change once for what it may not read, and nothing between two of those", async () => {
    const { goes } = await stands("a");
    loads();

    await goes("secret-one");
    await goes("secret-two");

    expect(mounts).toHaveLength(1);
    expect(told()).toEqual([change()]);
  });

  it("is told only of the last one when the answers about who may read come late", async () => {
    const waiting = new Map<string, (() => void)[]>();
    pluginSees.mockImplementation((_at: string, id: string) =>
      id === "a"
        ? Promise.resolve({ by: { viewer: null } })
        : new Promise((done) => {
            const answer = () => done({ by: { viewer: null } });
            waiting.set(id, [...(waiting.get(id) ?? []), answer]);
          }),
    );
    const { goes } = await stands("a");
    loads();
    const answers = (id: string) =>
      act(async () => {
        for (const answer of waiting.get(id) ?? []) answer();
      });

    await goes("b");
    await goes("c");
    expect(told()).toEqual([]);
    await answers("c");
    await answers("b");

    expect(mounts).toHaveLength(1);
    expect(told()).toEqual([change("c")]);
  });

  it("is told nothing while its page loads, and the hello brings the latest", async () => {
    const { goes } = await stands("a");

    await goes("b");
    await goes("c");

    expect(told()).toEqual([]);
    expect(loads()).toBe("c");
    await goes("d");
    expect(told()).toEqual([change("d")]);
  });

  it("is mounted as beside, with no fixed near", async () => {
    await stands("a");

    expect(only().plugin.near).toBeUndefined();
    expect(only().plugin.beside).toBeTypeOf("function");
  });

  it("draws no header of its own, since whoever lays it draws the bar", async () => {
    const { container } = await stands("a");

    expect(container.querySelector("header")).toBeNull();
    expect(container.querySelector("[data-tauri-drag-region]")).toBeNull();
  });

  it("is not closed by Escape anywhere in the window", async () => {
    const { onGone } = await stands("a");

    const unhandled = fireEvent.keyDown(document.body, { key: "Escape" });

    expect(onGone).not.toHaveBeenCalled();
    expect(unhandled).toBe(true);
  });

  it("leaves Escape to the view in front, which it does leave", async () => {
    const shut = vi.fn();
    const left = vi.fn();
    render(<PluginStage plugin="viewer" view="main" beside onGone={shut} />);
    render(<PluginStage plugin="viewer" view="main" onGone={() => {}} onLeave={left} />);
    await settle();

    fireEvent.keyDown(document.body, { key: "Escape" });

    expect(left).toHaveBeenCalledOnce();
    expect(shut).not.toHaveBeenCalled();
  });

  it("is closed when its page asks to leave", async () => {
    const { onGone } = await stands("a");

    await only().methods["ui.leave"].run(undefined);

    expect(onGone).toHaveBeenCalledOnce();
  });
});
