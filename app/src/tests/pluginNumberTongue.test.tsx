import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { ItemNow } from "../api/plugins";
import { adopt } from "../locales";

interface Made {
  id: string;
  call: ReturnType<typeof vi.fn>;
  bridge: { stop: ReturnType<typeof vi.fn>; stopped: boolean };
}
const made = vi.hoisted(() => [] as Made[]);
const page = vi.hoisted(() => ({
  heard: true,
  says: (): Promise<unknown> => Promise.resolve("done"),
}));

const rust = vi.hoisted(() => ({ items: [] as ItemNow[] }));

vi.mock("../api/plugins", () => ({
  pluginItems: async () => rust.items,
  pluginItemsForget: async () => undefined,
  pluginItemsUnlabel: vi.fn(async () => {
    const said = rust.items.filter((one) => one.countLabel);
    rust.items = rust.items.map(({ countLabel: _, ...one }) => one);
    return said.map((one) => one.plugin);
  }),
  pluginRuns: vi.fn(async () => []),
  pluginCall: vi.fn().mockResolvedValue({}),
  pluginsOpen: vi.fn(),
  pluginWorked: vi.fn(async () => undefined),
  pluginFailed: vi.fn(async () => "again"),
  pluginSees: vi.fn(async () => ({ locked: false, archived: false, by: {} })),
}));
vi.mock("../plugins/running/frame", async (original) => {
  const real = await original<typeof import("../plugins/running/frame")>();
  return {
    ...real,
    mountPlugin: vi.fn((into: HTMLElement, plugin: { id: string }) => {
      const frame = document.createElement("iframe");
      into.append(frame);
      const call = vi.fn(() => page.says());
      const bridge = { call, stop: vi.fn(), stopped: false, heard: page.heard };
      made.push({ id: plugin.id, call, bridge });
      return { frame, bridge, stop: bridge.stop, loaded: true };
    }),
  };
});

import { pluginItemsUnlabel } from "../api/plugins";
import { itemOf } from "../plugins/kept/items";
import { setOpen } from "../plugins/kept/opened";
import PluginHost from "../plugins/PluginHost";
import { IDLE_MS } from "../plugins/running/onDemand";

const plugin = (id: string, over: Partial<OpenPlugin> = {}): OpenPlugin => ({
  id,
  name: `Name of ${id}`,
  contributes: { commands: [{ id: "run", title: "Run" }], views: [], bars: [], blocks: [] },
  granted: ["ui.commands"],
  provenance: "reviewedToChangeTisty",
  sleeps: true,
  ...over,
});

const hosting = async (list: readonly OpenPlugin[]) => {
  render(<PluginHost load={() => Promise.resolve(list)} />);
  await act(() => vi.advanceTimersByTimeAsync(100));
};
const passed = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

beforeEach(() => {
  vi.useFakeTimers();
  made.length = 0;
  page.heard = true;
  page.says = () => Promise.resolve("done");
  vi.mocked(pluginItemsUnlabel).mockClear();
  rust.items = [];
});
afterEach(() => {
  cleanup();
  setOpen(null);
  adopt("en");
  vi.useRealTimers();
});

const numbered = (plugin: string, over: Partial<ItemNow> = {}): ItemNow => ({
  plugin,
  kind: "view",
  id: "board",
  hidden: false,
  disabled: false,
  active: false,
  count: 3,
  countLabel: "3 cards wait",
  ...over,
});
const asleep = async (...list: OpenPlugin[]) => {
  await hosting(list);
  for (let n = 0; n < 4; n++) await passed(IDLE_MS);
  made.length = 0;
};
const speaks = (tongue: string) =>
  act(async () => {
    adopt(tongue);
    await vi.advanceTimersByTimeAsync(10);
  });
const opened = () => made.map((one) => one.id);

describe("what a number says, once Tisty speaks another language", () => {
  it("wakes only those that show one with words", async () => {
    rust.items = [numbered("said"), numbered("plain", { countLabel: undefined })];
    await asleep(plugin("said"), plugin("plain"), plugin("silent"));

    await speaks("es");

    expect(opened()).toEqual(["said"]);
  });

  it("wakes one whose number this window has not read yet", async () => {
    await asleep(plugin("said"));
    rust.items = [numbered("said")];

    await speaks("es");

    expect(opened()).toEqual(["said"]);
    expect(itemOf("said", "view", "board")?.countLabel).toBeUndefined();
  });

  it("leaves the number alone while nobody says it again", async () => {
    rust.items = [numbered("said")];
    await asleep(plugin("said"));

    await speaks("es");
    await passed(IDLE_MS);

    expect(itemOf("said", "view", "board")).toMatchObject({ count: 3 });
    expect(itemOf("said", "view", "board")?.countLabel).toBeUndefined();
  });

  it("lets go of the words before it wakes who says them again", async () => {
    rust.items = [numbered("said")];
    await asleep(plugin("said"));
    let release: (whose: string[]) => void = () => {};
    vi.mocked(pluginItemsUnlabel).mockReturnValueOnce(
      new Promise((done) => {
        release = done;
      }),
    );

    await speaks("es");
    expect(opened()).toEqual([]);
    release(["said"]);
    await passed(10);

    expect(opened()).toEqual(["said"]);
  });

  it("wakes nobody when it is the same language, nor as Tisty opens", async () => {
    rust.items = [numbered("said")];
    await hosting([plugin("said")]);
    await speaks("en");

    expect(opened()).toEqual([]);
    expect(pluginItemsUnlabel).not.toHaveBeenCalled();
  });
});
