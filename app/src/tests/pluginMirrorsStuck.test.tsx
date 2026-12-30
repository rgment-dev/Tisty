import { act, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../locales";
import PluginMirrorsStuck from "../ui/PluginMirrorsStuck";

const ipc = vi.hoisted(() => ({
  stuck: null as string | null,
  heard: new Map<string, () => void>(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: () => Promise.resolve(ipc.stuck) }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: (name: string, then: () => void) => {
    ipc.heard.set(name, then);
    return Promise.resolve(() => ipc.heard.delete(name));
  },
}));

beforeEach(() => {
  ipc.stuck = null;
  ipc.heard.clear();
});

describe("the mirrors of the plugins that stopped", () => {
  it("says nothing while they go", async () => {
    render(<PluginMirrorsStuck />);
    await act(async () => {});
    expect(screen.queryByRole("status")).toBeNull();
  });

  it.each([
    ["unread", "pluginMirrorsUnread"],
    ["newer", "pluginMirrorsNewer"],
    ["before", "pluginMirrorsBefore"],
  ] as const)("says why when it is %s", async (why, said) => {
    ipc.stuck = why;
    render(<PluginMirrorsStuck />);
    const told = await screen.findByRole("status");
    expect(told.textContent).toContain(t("pluginMirrorsStuck"));
    expect(told.textContent).toContain(t(said));
  });

  it("goes once they go on again, with nobody opening the page again", async () => {
    ipc.stuck = "before";
    const { unmount } = render(<PluginMirrorsStuck />);
    await screen.findByRole("status");
    ipc.stuck = null;
    act(() => ipc.heard.get("pluginMirrors")?.());
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    unmount();
    await waitFor(() => expect(ipc.heard.has("pluginMirrors")).toBe(false));
  });
});
