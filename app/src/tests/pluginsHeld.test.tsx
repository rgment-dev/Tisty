import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Listed } from "../api/pluginKeeping";
import type { OpenPlugin } from "../api/pluginOpened";
import { adopt, fill, t } from "../locales";

const ipc = vi.hoisted(() => ({
  calls: [] as string[],
  answers: {} as Record<string, () => unknown>,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string) => {
    ipc.calls.push(cmd);
    return ipc.answers[cmd]?.() ?? null;
  },
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));

import { setOpen } from "../plugins/kept/opened";
import PluginsHeld from "../plugins/running/PluginsHeld";

const diary = { id: "diary", name: "Diary", granted: [] } as unknown as OpenPlugin;

const listing = (safe: Listed["safe"], standing = "safe") =>
  ({ community: false, safe, mermaid: null, plugins: [{ id: "diary", standing }] }) as Listed;

const starts = async (open: OpenPlugin[]) => {
  render(<PluginsHeld />);
  await act(async () => setOpen(open));
};

const note = () => screen.queryByTestId("plugins-held");

describe("a start that left every plugin out", () => {
  beforeEach(() => {
    adopt("es");
    ipc.calls = [];
    ipc.answers = {
      plugins_listed: () => listing({ suspect: null, all: true }),
      plugins_open: () => [diary],
    };
  });
  afterEach(() => {
    cleanup();
    setOpen(null);
  });

  it("says why and that nothing saved was lost, and brings them back there and then", async () => {
    await starts([]);

    expect((await screen.findByTestId("plugins-held")).textContent).toContain(t("pluginsHeldWhy"));
    await userEvent.click(screen.getByRole("button", { name: t("pluginsResume") }));

    await waitFor(() => expect(note()).toBeNull());
    expect(ipc.calls).toContain("plugins_resume");
    expect(ipc.calls).toContain("plugins_open");
  });

  it("goes once they were asked for again, though none of them opened", async () => {
    ipc.answers.plugins_open = () => [];
    await starts([]);
    await screen.findByTestId("plugins-held");
    await userEvent.click(screen.getByRole("button", { name: t("pluginsResume") }));

    await waitFor(() => expect(note()).toBeNull());
  });

  it("stays and says why when they could not be asked for", async () => {
    ipc.answers.plugins_resume = () => Promise.reject({ code: "unwritable" });
    await starts([]);
    await userEvent.click(await screen.findByRole("button", { name: t("pluginsResume") }));

    await waitFor(() => expect(note()?.querySelector(".text-urgent")).toBeTruthy());
  });

  it("names the one it is laid on when only one could be", async () => {
    ipc.answers.plugins_listed = () => listing({ suspect: "Diario", all: true });
    await starts([]);

    expect(await screen.findByText(fill("pluginsHeldSuspect", "Diario"))).toBeTruthy();
  });

  it("goes once closed and stays away", async () => {
    await starts([]);
    await screen.findByTestId("plugins-held");
    await userEvent.click(screen.getByRole("button", { name: t("close") }));
    await act(async () => setOpen([diary]));
    await act(async () => setOpen([]));

    expect(note()).toBeNull();
  });

  it("asks nothing when a plugin is open, nor before the list is in", async () => {
    render(<PluginsHeld />);
    await act(async () => setOpen([diary]));

    expect(ipc.calls).not.toContain("plugins_listed");
  });

  it("says nothing of a start that only left the community out, nor when none waits", async () => {
    ipc.answers.plugins_listed = () => listing({ suspect: null, all: false });
    await starts([]);
    await waitFor(() => expect(ipc.calls).toContain("plugins_listed"));
    expect(note()).toBeNull();
    cleanup();
    ipc.answers.plugins_listed = () => listing({ suspect: null, all: true }, "ready");
    await starts([]);

    expect(note()).toBeNull();
  });
});
