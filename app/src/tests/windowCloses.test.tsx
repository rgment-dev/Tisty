import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { t } from "../locales";
import WindowChrome from "../ui/WindowChrome";

const ipc = vi.hoisted(() => ({ calls: [] as string[], refuses: false, closed: 0 }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    ipc.calls.push(cmd);
    return ipc.refuses ? Promise.reject("not found") : Promise.resolve(null);
  },
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    minimize: () => Promise.resolve(),
    toggleMaximize: () => Promise.resolve(),
    close: () => {
      ipc.closed++;
      return Promise.resolve();
    },
    isFocused: () => Promise.resolve(true),
    onFocusChanged: () => Promise.resolve(() => {}),
  }),
}));

beforeEach(() => {
  ipc.calls = [];
  ipc.refuses = false;
  ipc.closed = 0;
});

it("closes by the way that never waits behind what reads the history", () => {
  render(<WindowChrome />);
  fireEvent.click(screen.getByRole("button", { name: t("close") }));
  expect(ipc.calls).toContain("window_closes");
  expect(ipc.closed).toBe(0);
});

it("closes the usual way where that one is refused", async () => {
  ipc.refuses = true;
  render(<WindowChrome />);
  fireEvent.click(screen.getByRole("button", { name: t("close") }));
  await vi.waitFor(() => expect(ipc.closed).toBe(1));
});
