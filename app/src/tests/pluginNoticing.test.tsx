import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import { useNoticing } from "../plugins/calls/live/noticing";
import { BridgeRefusal } from "../plugins/kept/refusal";
import { opensWhenAsked } from "../plugins/running/onDemand";

const heard = vi.hoisted(() => ({ told: {} as Record<string, (event: unknown) => void> }));
vi.mock("../api/events", () => ({
  onTold: vi.fn(async (name: string, does: (event: unknown) => void) => {
    heard.told[name] = does;
    return () => undefined;
  }),
}));
vi.mock("../api/pluginPlaces", () => ({ pluginPlacesHeard: vi.fn(async () => undefined) }));
vi.mock("../plugins/kept/opened", async (real) => ({
  ...(await real<typeof import("../plugins/kept/opened")>()),

  openPlugins: vi.fn(() => [{ id: "notes" }]),
}));
vi.mock("../plugins/kept/offered", async (real) => ({
  ...(await real<typeof import("../plugins/kept/offered")>()),
  offered: () => ({}),
}));
vi.mock("../plugins/running/health", async (real) => ({
  ...(await real<typeof import("../plugins/running/health")>()),
  reopened: vi.fn(async () => undefined),
}));
vi.mock("../plugins/running/tended", () => ({
  tended: (_: string, asked: Promise<unknown>) => asked,
}));

import { pluginPlacesHeard } from "../api/pluginPlaces";

const release = vi.fn();
const call = vi.fn<(method: string, args: unknown, within?: number) => Promise<unknown>>();
const pages = {
  hold: vi.fn(() => release),
  placed: vi.fn(
    async () => ({ frame: { bridge: { call, stopped: false, heard: true } } }) as never,
  ),
};

function Host() {
  useNoticing(pages);
  return null;
}

const tells = async (plugin: string, places: readonly string[]) => {
  await act(async () => {
    heard.told.pluginPlaces?.({ payload: { ticket: "t1", plugin, places } });
  });
};

beforeEach(() => {
  call.mockReset().mockResolvedValue(null);
  render(<Host />);
});
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("a folder of a plugin that changed", () => {
  it("is told to its page by its name alone, each in turn, and the page is let go of", async () => {
    await tells("notes", ["inbox", "drafts"]);
    expect(call.mock.calls.map(([method, args]) => [method, args])).toEqual([
      ["places.changed", { place: "inbox" }],
      ["places.changed", { place: "drafts" }],
    ]);
    expect(pages.hold).toHaveBeenCalledWith("notes");
    expect(release).toHaveBeenCalledOnce();
    expect(pluginPlacesHeard).toHaveBeenCalledWith("t1", ["inbox", "drafts"], undefined);
  });

  it("is told again later when no page could hear it, and not when the page failed", async () => {
    await tells("other", ["inbox"]);
    expect(pluginPlacesHeard).toHaveBeenLastCalledWith("t1", [], undefined);
    call.mockRejectedValueOnce(new BridgeRefusal("stopped"));
    await tells("notes", ["inbox", "drafts"]);
    expect(pluginPlacesHeard).toHaveBeenLastCalledWith("t1", [], undefined);
    call.mockRejectedValueOnce(new BridgeRefusal("failed"));
    await tells("notes", ["inbox", "drafts"]);
    expect(pluginPlacesHeard).toHaveBeenLastCalledWith("t1", ["inbox", "drafts"], undefined);
    expect(call).toHaveBeenLastCalledWith("places.changed", { place: "drafts" }, expect.anything());
  });

  it("asks no more of a page that went silent, and says which one it was", async () => {
    call.mockResolvedValueOnce(null).mockRejectedValueOnce(new BridgeRefusal("timeout"));
    await tells("notes", ["inbox", "drafts", "sent"]);
    expect(call).toHaveBeenCalledTimes(2);
    expect(pluginPlacesHeard).toHaveBeenLastCalledWith("t1", ["inbox"], "drafts");
    call.mockRejectedValueOnce(new BridgeRefusal("timeout"));
    await tells("notes", ["drafts"]);
    expect(pluginPlacesHeard).toHaveBeenLastCalledWith("t1", [], "drafts");
  });

  it("opens the page only of a plugin that may hear it", () => {
    const opens = (granted: string[]) => opensWhenAsked({ granted } as unknown as OpenPlugin);
    expect(opens(["files.hear"])).toBe(true);
    expect(opens(["files.read"])).toBe(false);
  });
});
