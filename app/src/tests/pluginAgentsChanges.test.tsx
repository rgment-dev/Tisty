import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
const tauri = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));

import { pluginCall } from "../api/plugins";
import { t } from "../locales";
import { CHANGE_METHOD, settlesChanges } from "../plugins/asking/changesAsking";
import { handOf } from "../plugins/kept/gesture";
import { forgetNoes, NOES_IN_A_ROW } from "../plugins/kept/noes";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";
import { change } from "./agentChange";

const plugin = {
  id: "acme",
  name: "Acme",
  provenance: "reviewed",
  granted: ["agents.resolve"],
} as unknown as OpenPlugin;

const ask = ({ allowed = true, signal = undefined as AbortSignal | undefined } = {}) =>
  settlesChanges(
    plugin,
    handOf(() => allowed),
  )[CHANGE_METHOD].run({ id: "d1", kind: "proposal", print: "q1", leaning: "discard" }, signal);

const settledDialog = async () => {
  await screen.findByRole("dialog");
  await act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
};
const press = (word: Parameters<typeof t>[0]) =>
  userEvent.click(screen.getByRole("button", { name: t(word) }));
const did = () =>
  tauri.invoke.mock.calls
    .filter(([command]) => command === "agent_doc")
    .map(([, args]) => args.asked.do);

beforeEach(() => {
  forgetNoes();
  vi.mocked(pluginCall).mockReset().mockResolvedValue(change());
  tauri.invoke.mockReset().mockResolvedValue(null);
  render(<PluginAsking />);
});
afterEach(cleanup);

it("answers nothing by itself, and tells the plugin only that it was approved", async () => {
  const answered = ask();
  await settledDialog();
  expect(did()).toEqual([]);
  await press("agentApproveChange");
  await expect(answered).resolves.toStrictEqual({ answer: "done" });
  expect(did()).toEqual(["approve"]);
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("discards it, and tells the plugin no more than if it had been closed", async () => {
  const answered = ask();
  await settledDialog();
  await press("agentDiscardChange");
  await expect(answered).resolves.toStrictEqual({ answer: "declined" });
  expect(did()).toEqual(["discard"]);
});

it("closes for later, settles nothing, and opens again on the next press", async () => {
  const answered = ask();
  await settledDialog();
  await userEvent.keyboard("{Escape}");
  await expect(answered).resolves.toStrictEqual({ answer: "declined" });
  expect(did()).toEqual([]);

  const halt = new AbortController();
  const again = ask({ signal: halt.signal });
  expect(await screen.findByRole("dialog")).toBeTruthy();
  act(() => halt.abort());
  await again;
});

it("asks nothing more after so many closed in a row", async () => {
  for (let n = 0; n < NOES_IN_A_ROW; n += 1) {
    const answered = ask();
    await settledDialog();
    await userEvent.keyboard("{Escape}");
    await answered;
  }
  await expect(ask()).resolves.toStrictEqual({ answer: "declined" });
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("says why it could not be done, and tells the plugin it failed", async () => {
  tauri.invoke.mockRejectedValue({ code: "agentProposalChanged" });
  const answered = ask();
  await settledDialog();
  await press("agentApproveChange");
  expect((await screen.findByRole("alert")).textContent).toContain(t("agentProposalChanged"));
  await press("close");
  await expect(answered).resolves.toStrictEqual({ answer: "failed" });
});

it("tells it was approved though the hook could not be registered here", async () => {
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      constructor(private readonly tell: (all: object[]) => void) {}
      observe() {
        this.tell([{ isIntersecting: true, intersectionRatio: 1 }]);
      }
      disconnect() {}
    },
  );
  const registers = {
    does: "registers",
    name: "guard.sh",
    script: null,
    event: "before-tool",
    tools: "shell",
    seconds: 10,
    agents: ["claude-code"],
    source: null,
    distro: null,
    came: null,
    needs: null,
    warns: [],
    everywhere: false,
    door: true,
    paused: false,
    files: [],
    idle: [],
  } as const;
  vi.mocked(pluginCall).mockResolvedValue(change({ against: "registered", registers }));
  tauri.invoke.mockImplementation(async (command: string) => {
    if (command === "agent_hook_register") throw { code: "agentHookChangedSince" };
    return null;
  });
  const answered = ask();
  await settledDialog();
  await press("agentApproveRegister");
  await screen.findByRole("alert");
  await press("close");
  await expect(answered).resolves.toStrictEqual({ answer: "done" });
  vi.unstubAllGlobals();
});

it("opens nothing without a gesture", async () => {
  await expect(ask({ allowed: false })).rejects.toMatchObject({ code: "denied" });
  expect(pluginCall).not.toHaveBeenCalled();
});
