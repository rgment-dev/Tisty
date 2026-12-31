import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { Drafted } from "../draftSettling";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  pluginSees: vi.fn(async () => ({ by: { acme: [] }, hidden: [] })),
  callToken: () => "token",
}));
const tauri = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));

import { pluginCall, pluginSees } from "../api/plugins";
import { t } from "../locales";
import { DRAFT_METHOD, settlesDrafts } from "../plugins/asking/draftsAsking";
import { handOf } from "../plugins/kept/gesture";
import { forgetNoes, NOES_IN_A_ROW } from "../plugins/kept/noes";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";

const plugin = {
  id: "acme",
  name: "Acme",
  provenance: "reviewed",
  granted: ["agents.write"],
} as unknown as OpenPlugin;

const whom = (assistant: string, more = {}) => ({
  here: true,
  assistant,
  suggested: false,
  files: [{ path: `${assistant}/style.md`, text: `For ${assistant}.` }],
  lands: [],
  blocked: null,
  ...more,
});
const DRAFT: Drafted = {
  id: "d1",
  kind: "rule",
  name: "style",
  print: "p1",
  at: "2026-12-17T10:00:00Z",
  via: "Claude Code",
  fits: true,
  files: [{ path: "style", text: "Raw." }],
  hook: null,
  whoms: [whom("claude"), whom("copilot", { suggested: true })],
};

const ask = ({
  allowed = true,
  signal = undefined as AbortSignal | undefined,
  leaning = undefined as "approve" | "discard" | undefined,
} = {}) =>
  settlesDrafts(
    plugin,
    handOf(() => allowed),
  )[DRAFT_METHOD].run({ id: "d1", print: "p1", ...(leaning && { leaning }) }, signal);

const settledDialog = async () => {
  await screen.findByRole("dialog");
  await act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
};
const press = (word: Parameters<typeof t>[0]) =>
  userEvent.click(screen.getByRole("button", { name: t(word) }));
const sent = (command: string) => tauri.invoke.mock.calls.filter(([one]) => one === command);

beforeEach(() => {
  forgetNoes();
  vi.mocked(pluginCall).mockReset().mockResolvedValue(DRAFT);
  tauri.invoke.mockReset().mockImplementation(async (command: string) => {
    return command === "agent_draft_approve" ? { id: "style.md", title: "style" } : null;
  });
  render(<PluginAsking />);
});
afterEach(cleanup);

it("shows the words for whom it is meant, and approves it for whom the person picks", async () => {
  const answered = ask();
  await settledDialog();
  expect(screen.getByText("For copilot.")).toBeTruthy();

  await userEvent.selectOptions(screen.getByRole("combobox"), "0");
  expect(screen.getByText("For claude.")).toBeTruthy();
  await press("agentDraftApprove");

  await expect(answered).resolves.toStrictEqual({ answer: "done", id: "style.md" });
  expect(sent("agent_draft_approve")[0][1]).toStrictEqual({
    id: "d1",
    print: "p1",
    hereOnly: true,
    assistant: "claude",
  });
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("keeps the id of what was made from a plugin that may not read it", async () => {
  vi.mocked(pluginSees).mockResolvedValueOnce({ by: {}, hidden: [] } as never);
  const answered = ask();
  await settledDialog();
  await press("agentDraftApprove");
  await expect(answered).resolves.toStrictEqual({ answer: "done", id: null });
});

it("discards it when the person says so", async () => {
  const answered = ask();
  await settledDialog();
  await press("agentDiscardChange");
  await expect(answered).resolves.toStrictEqual({ answer: "declined", id: null });
  expect(sent("agent_draft_discard")).toHaveLength(1);
  expect(sent("agent_draft_approve")).toHaveLength(0);
});

it("closes for later, settles nothing, and opens again on the next press", async () => {
  const answered = ask();
  await settledDialog();
  await press("close");
  await expect(answered).resolves.toStrictEqual({ answer: "declined", id: null });
  expect(sent("agent_draft_discard")).toHaveLength(0);

  const halt = new AbortController();
  const again = ask({ signal: halt.signal });
  expect(await screen.findByRole("dialog")).toBeTruthy();
  act(() => halt.abort());
  await again;
});

it("makes the button they pressed in the plugin stand out, and answers nothing for them", async () => {
  const looks = () =>
    (["agentDraftApprove", "agentDiscardChange"] as const).map((word) =>
      screen.getByRole("button", { name: t(word) }).className.includes("bg-accent"),
    );
  for (const [leaning, stand] of [
    [undefined, [true, false]],
    ["approve", [true, false]],
    ["discard", [false, true]],
  ] as const) {
    forgetNoes();
    const answered = ask({ leaning });
    await settledDialog();
    expect(looks()).toStrictEqual(stand);
    await press("close");
    await expect(answered).resolves.toStrictEqual({ answer: "declined", id: null });
  }
  expect(sent("agent_draft_discard")).toHaveLength(0);
  expect(sent("agent_draft_approve")).toHaveLength(0);
});

it("asks nothing more after so many closed in a row", async () => {
  for (let n = 0; n < NOES_IN_A_ROW; n += 1) {
    const answered = ask();
    await settledDialog();
    await press("close");
    await answered;
  }
  await expect(ask()).resolves.toStrictEqual({ answer: "declined", id: null });
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("says why it could not be made, and tells the plugin it failed", async () => {
  tauri.invoke.mockImplementation(async (command: string) => {
    if (command === "agent_draft_approve") throw { code: "agentDraftNoYes" };
    return null;
  });
  const answered = ask();
  await settledDialog();
  await press("agentDraftApprove");
  expect(await screen.findByRole("alert")).toBeTruthy();
  await waitFor(() => expect(screen.getByRole("button", { name: t("close") })).toBeTruthy());
  await press("close");
  await expect(answered).resolves.toStrictEqual({ answer: "failed", id: null });
});

it("offers no approval where it cannot be made", async () => {
  vi.mocked(pluginCall).mockResolvedValue({ ...DRAFT, fits: false });
  const halt = new AbortController();
  const answered = ask({ signal: halt.signal });
  await settledDialog();
  expect(screen.queryByRole("button", { name: t("agentDraftApprove") })).toBeNull();
  expect(screen.getByRole("button", { name: t("agentDiscardChange") })).toBeTruthy();
  act(() => halt.abort());
  await answered;
});

it("opens nothing without a gesture", async () => {
  await expect(ask({ allowed: false })).rejects.toMatchObject({ code: "denied" });
  expect(pluginCall).not.toHaveBeenCalled();
});
