import { act, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fill, t } from "../locales";
import PluginMirrorsStuck from "../ui/PluginMirrorsStuck";

const ipc = vi.hoisted(() => ({
  stuck: null as unknown,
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
  ] as const)("says why when it is %s", async (why, said) => {
    ipc.stuck = { why };
    render(<PluginMirrorsStuck />);
    const told = await screen.findByRole("status");
    expect(told.textContent).toContain(t("pluginMirrorsStuck"));
    expect(told.textContent).toContain(t(said));
  });

  it("names the plugins when it is only some of them", async () => {
    ipc.stuck = { why: "unready", plugins: ["one.example", "two.example"] };
    render(<PluginMirrorsStuck />);
    const told = await screen.findByRole("status");
    expect(told.textContent).toContain(fill("pluginMirrorsStuckOf", "one.example · two.example"));
    expect(told.textContent).toContain(t("pluginMirrorsUnready"));
  });

  it.each([
    ["denied", "pluginMirrorsDenied"],
    ["anew", "pluginMirrorsAnew"],
  ] as const)("says how to go on when it is %s", async (why, said) => {
    ipc.stuck = { why, plugins: ["agents"] };
    render(<PluginMirrorsStuck of="agents" />);
    const told = await screen.findByRole("status");
    expect(told.textContent).toContain(fill("pluginMirrorsStuckOf", "agents"));
    expect(told.textContent).toContain(t(said));
  });

  it("tells in the page of one plugin only what stops its own", async () => {
    ipc.stuck = { why: "unready", plugins: ["one.example", "two.example"] };
    const { unmount } = render(<PluginMirrorsStuck of="two.example" />);
    const told = await screen.findByRole("status");
    expect(told.textContent).toContain(fill("pluginMirrorsStuckOf", "two.example"));
    unmount();
    render(<PluginMirrorsStuck of="other.example" />);
    await act(async () => {});
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("goes once they go on again, with nobody opening the page again", async () => {
    ipc.stuck = { why: "unread" };
    const { unmount } = render(<PluginMirrorsStuck />);
    await screen.findByRole("status");
    ipc.stuck = null;
    act(() => ipc.heard.get("pluginMirrors")?.());
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    unmount();
    await waitFor(() => expect(ipc.heard.has("pluginMirrors")).toBe(false));
  });
});
