import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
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

import { AGENTS_BROUGHT } from "../agentsSync";
import { pluginCall } from "../api/plugins";
import { fill, t } from "../locales";
import { IMPORT_METHOD, importsAgents } from "../plugins/calls/agents/agentsImporting";
import { handOf } from "../plugins/kept/gesture";
import { forgetNoes, NOES_IN_A_ROW } from "../plugins/kept/noes";
import PluginAsking from "../ui/PluginAsking";

const call = vi.mocked(pluginCall);
const plugin = {
  id: "acme",
  name: "Acme",
  provenance: "reviewed",
  granted: ["agents.import"],
} as unknown as OpenPlugin;

const RULE = {
  at: "/home/me/.claude/rules/secret-name.md",
  name: "secret-name.md",
  kind: "rule",
  skip: null,
  held: false,
};
const LOOK = {
  consented: true,
  allOn: true,
  folder: "f",
  asks: false,
  assistants: [{ id: "claude", name: "Claude", files: [RULE] }],
  both: [],
  loose: [],
  unled: [],
};
const ROUND = { told: [], both: [], loose: [], unled: [] };

const ask = ({
  allowed = true,
  args = {} as unknown,
  signal = undefined as AbortSignal | undefined,
} = {}) =>
  importsAgents(
    plugin,
    handOf(() => allowed),
  )[IMPORT_METHOD].run(args, signal);

const button = (word: Parameters<typeof t>[0]) => screen.getByRole("button", { name: t(word) });

async function pick() {
  await userEvent.click(await screen.findByRole("button", { name: /Claude/ }));
  await userEvent.click(screen.getByRole("checkbox"));
}

beforeEach(() => {
  call.mockReset();
  call.mockResolvedValue(null);
  forgetNoes();
  tauri.invoke.mockReset();
  tauri.invoke.mockImplementation(async (command: string) => {
    if (command === "agents_look") return LOOK;
    if (command === "agents_bring")
      return { made: 1, syncs: true, refused: [], round: ROUND, paused: [] };
    return null;
  });
});

afterEach(cleanup);

it("tells the plugin how many came in and nothing of what they are", async () => {
  const heard = vi.fn();
  window.addEventListener(AGENTS_BROUGHT, heard);
  render(<PluginAsking />);
  const answered = ask();
  await screen.findByText(fill("pluginImportBy", "Acme"));
  await pick();
  await userEvent.click(button("agentsBring"));
  await userEvent.click(await screen.findByRole("button", { name: t("agentsDone") }));

  const said = await answered;
  expect(said).toStrictEqual({ answer: "done", brought: 1 });
  expect(JSON.stringify(said)).not.toContain("secret-name");
  expect(call).toHaveBeenCalledExactlyOnceWith("acme", IMPORT_METHOD, {}, "token");
  expect(tauri.invoke).toHaveBeenCalledWith("agents_bring", { chosen: [RULE.at], sync: null });
  expect(heard).toHaveBeenCalled();
  window.removeEventListener(AGENTS_BROUGHT, heard);
});

it("ticks nothing for the person", async () => {
  render(<PluginAsking />);
  const answered = ask();
  await userEvent.click(await screen.findByRole("button", { name: /Claude/ }));
  expect(screen.getByRole<HTMLInputElement>("checkbox").checked).toBe(false);
  await userEvent.click(button("agentsNotNow"));
  await expect(answered).resolves.toStrictEqual({ answer: "declined", brought: 0 });
  expect(tauri.invoke).not.toHaveBeenCalledWith("agents_bring", expect.anything());
});

it.each([
  ["it could not be brought", () => Promise.reject({ code: "storeBusy" }), "agentsNotNow"],
  [
    "each was turned away",
    async () => ({
      made: 0,
      syncs: true,
      refused: [{ at: RULE.at, reason: "secret", why: "" }],
      round: ROUND,
      paused: [],
    }),
    "agentsDone",
  ],
] as const)("answers failed, never declined, when %s", async (_why, brings, closes) => {
  tauri.invoke.mockImplementation(async (command: string) => {
    if (command === "agents_look") return LOOK;
    return command === "agents_bring" ? brings() : null;
  });
  render(<PluginAsking />);
  const answered = ask();
  await pick();
  await userEvent.click(button("agentsBring"));
  const close = await screen.findByRole("button", { name: t(closes) });
  await waitFor(() => expect(close).toHaveProperty("disabled", false));
  await userEvent.click(close);
  await expect(answered).resolves.toStrictEqual({ answer: "failed", brought: 0 });
});

it("stays open while it brings, so what came in is always told", async () => {
  let done: (said: unknown) => void = () => undefined;
  tauri.invoke.mockImplementation((command: string) =>
    command === "agents_look"
      ? Promise.resolve(LOOK)
      : new Promise((resolve) => {
          done = resolve;
        }),
  );
  render(<PluginAsking />);
  const answered = ask();
  await screen.findByText(fill("pluginImportBy", "Acme"));
  await pick();
  await userEvent.click(button("agentsBring"));
  await userEvent.keyboard("{Escape}");
  expect(screen.getByRole("dialog")).toBeTruthy();

  await act(async () => done({ made: 2, syncs: true, refused: [], round: ROUND, paused: [] }));
  await userEvent.keyboard("{Escape}");
  await expect(answered).resolves.toStrictEqual({ answer: "done", brought: 2 });
});

it("opens only on a click or a key of the person, and only once Rust lets it", async () => {
  render(<PluginAsking />);
  await expect(ask({ allowed: false })).rejects.toMatchObject({ code: "denied" });
  expect(call).not.toHaveBeenCalled();

  call.mockRejectedValue("agents-off");
  await expect(ask()).rejects.toMatchObject({ code: "agents-off" });
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("may be asked again after a no, until there were too many in a row", async () => {
  render(<PluginAsking />);
  for (let n = 0; n < NOES_IN_A_ROW; n += 1) {
    const answered = ask();
    await userEvent.click(await screen.findByRole("button", { name: t("agentsNotNow") }));
    await expect(answered).resolves.toMatchObject({ answer: "declined" });
  }
  await expect(ask()).resolves.toStrictEqual({ answer: "declined", brought: 0 });
  expect(call).toHaveBeenCalledTimes(NOES_IN_A_ROW);
});

it("looks again when the plugin asks it to, with what is new ticked", async () => {
  tauri.invoke.mockImplementation(async (command: string) =>
    command === "agents_rescan" ? LOOK : null,
  );
  render(<PluginAsking />);
  const answered = ask({ args: { again: true } });
  await userEvent.click(await screen.findByRole("button", { name: /Claude/ }));

  expect(screen.getByRole<HTMLInputElement>("checkbox").checked).toBe(true);
  expect(tauri.invoke).not.toHaveBeenCalledWith("agents_look");
  await userEvent.click(button("agentsNotNow"));
  await expect(answered).resolves.toStrictEqual({ answer: "declined", brought: 0 });
});

const NOTHING = { ...LOOK, assistants: [{ id: "claude", name: "Claude", files: [] }] };

it.each([
  ["nothing to bring counts no no", NOTHING, NOES_IN_A_ROW + 1],
  ["something to bring counts each no", LOOK, NOES_IN_A_ROW],
])("closed after looking again with %s", async (_, found, reached) => {
  tauri.invoke.mockImplementation(async (command: string) =>
    command === "agents_rescan" ? found : null,
  );
  render(<PluginAsking />);
  for (let n = 0; n <= NOES_IN_A_ROW; n += 1) {
    const answered = ask({ args: { again: true } });
    if (n < reached) {
      await screen.findByRole("dialog");
      await waitFor(() => expect(tauri.invoke).toHaveBeenCalledTimes(n + 1));
      await act(async () => {});
      await userEvent.keyboard("{Escape}");
    }
    await expect(answered).resolves.toMatchObject({ answer: "declined" });
  }
  expect(call).toHaveBeenCalledTimes(reached);
});

it("counts what there is as seen once the person looks again through a plugin", async () => {
  localStorage.setItem("tisty:agents-seen", JSON.stringify({ names: ["{home}/old.md"] }));
  tauri.invoke.mockImplementation(async (command: string) =>
    command === "agents_rescan" ? LOOK : null,
  );
  render(<PluginAsking />);
  const answered = ask({ args: { again: true } });
  await screen.findByRole("dialog");

  expect(JSON.parse(localStorage.getItem("tisty:agents-seen") ?? "1")).toBeNull();
  await userEvent.click(await screen.findByRole("button", { name: t("agentsNotNow") }));
  await answered;
});
