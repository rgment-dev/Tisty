import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
const tauri = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));

import { AGENTS_BROUGHT, AGENTS_CHANGED } from "../agentsSync";
import { pluginCall } from "../api/plugins";
import { fill, t } from "../locales";
import { SYNC_METHOD, syncsAgents, TURN_METHOD } from "../plugins/calls/agents/agentsSyncing";
import { type Hand, handOf, oneGesture } from "../plugins/kept/gesture";
import { forgetNoes, NOES_IN_A_ROW } from "../plugins/kept/noes";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";

const call = vi.mocked(pluginCall);
const plugin = {
  id: "acme",
  name: "Acme",
  provenance: "reviewed",
  granted: ["agents.write"],
} as unknown as OpenPlugin;

const LIT = {
  folder: "f",
  held: 1,
  consented: true,
  allOn: true,
  assistants: [
    { id: "claude", name: "Claude", on: true },
    { id: "codex", name: "Codex", on: false },
  ],
};
const ROUND = { told: [], both: [], loose: [], unled: [] };
const UNLED = { ...ROUND, unled: ["gemini"] };

let state: typeof LIT & { unread?: boolean };
let round: unknown;
let brings: (sync: boolean | null) => unknown;
beforeEach(() => {
  call.mockReset().mockResolvedValue(null);
  forgetNoes();
  state = LIT;
  round = ROUND;
  brings = (sync) => {
    state = { ...LIT, allOn: sync === true };
    return { made: 0, syncs: sync, refused: [], round: ROUND, paused: [] };
  };
  tauri.invoke.mockReset().mockImplementation(async (command: string, args?: { sync: boolean }) => {
    if (command === "agents_state") return state;
    if (command === "agents_round" || command === "agents_turn" || command === "agents_lead")
      return round;
    if (command === "agents_bring") return brings(args?.sync ?? null);
    if (command === "agents_look")
      return {
        ...ROUND,
        ...(round as object),
        consented: state.consented,
        allOn: state.allOn,
        folder: state.folder,
        asks: false,
        assistants: [
          {
            id: "claude",
            name: "Claude",
            files: [
              { at: "/a/CLAUDE.md", name: "CLAUDE.md", kind: "rule", skip: null, held: false },
            ],
          },
        ],
      };
    return null;
  });
});
afterEach(cleanup);

const always = handOf(() => true);
const sync = (hand: Hand = always, signal?: AbortSignal) =>
  syncsAgents(plugin, hand)[SYNC_METHOD].run({}, signal);
const turn = (args: unknown, hand: Hand = always) =>
  syncsAgents(plugin, hand)[TURN_METHOD].run(args);
const did = () => tauri.invoke.mock.calls.map(([command]) => command);
const button = (word: Parameters<typeof t>[0]) => screen.getByRole("button", { name: t(word) });
const press = async (word: Parameters<typeof t>[0]) => {
  await screen.findByRole("button", { name: t(word) });
  await waitFor(() => expect(button(word)).toHaveProperty("disabled", false));
  await userEvent.click(button(word));
};

describe("agents.runSync", () => {
  it("looks again and writes at once where this computer said yes, with no dialog", async () => {
    const heard = vi.fn();
    window.addEventListener(AGENTS_BROUGHT, heard);
    render(<PluginAsking />);
    await expect(sync()).resolves.toStrictEqual({ answer: "done" });
    expect(call).toHaveBeenCalledExactlyOnceWith("acme", SYNC_METHOD, {}, "token");
    expect(did()).toEqual(["agents_state", "agents_round"]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(heard).toHaveBeenCalledOnce();
    window.removeEventListener(AGENTS_BROUGHT, heard);
  });

  it("opens the first dialog before the first yes, and writes nothing until it is given", async () => {
    state = { ...LIT, consented: false, allOn: false };
    render(<PluginAsking />);
    const answered = sync();
    expect(await screen.findByText(t("agentsFirstTitle"))).toBeTruthy();
    expect(screen.queryByText(fill("pluginImportBy", "Acme"))).toBeNull();
    expect(did()).not.toContain("agents_round");
    expect(did()).not.toContain("agents_bring");

    await press("agentsBringSync");
    await press("agentsDone");
    await expect(answered).resolves.toStrictEqual({ answer: "done" });
  });

  it.each([
    ["they close it", undefined, "declined"],
    ["they only bring", { made: 1 }, "declined"],
    ["nothing they chose could be brought", { made: 0 }, "failed"],
  ] as const)("does not say done when %s", async (_why, brought, answer) => {
    state = { ...LIT, consented: false, allOn: false };
    if (brought)
      brings = () => {
        state = { ...LIT, allOn: false };
        return { ...brought, syncs: false, refused: [], round: ROUND, paused: [] };
      };
    render(<PluginAsking />);
    const answered = sync();
    await screen.findByText(t("agentsFirstTitle"));
    if (brought) {
      await press("agentsBring");
      await press("agentsDone");
    } else await userEvent.keyboard("{Escape}");
    await expect(answered).resolves.toStrictEqual({ answer });
  });

  it("asks about what waits for the person, and says done even if they leave it", async () => {
    round = UNLED;
    render(<PluginAsking />);
    const answered = sync();
    await screen.findByRole("dialog");
    await press("agentsLeavePaused");
    await expect(answered).resolves.toStrictEqual({ answer: "done" });
    expect(did()).not.toContain("agents_lead");
  });

  it("lets no press through until the dialog has been seen", async () => {
    round = UNLED;
    render(<PluginAsking />);
    const answered = sync();
    await screen.findByRole("dialog");
    expect(button("agentsLeadAgain")).toHaveProperty("disabled", true);
    await press("agentsLeadAgain");
    await expect(answered).resolves.toStrictEqual({ answer: "done" });
    expect(did()).toContain("agents_lead");
  });

  it("counts that time from each question, however long the look took", async () => {
    round = { ...ROUND, unled: ["gemini", "codex"] };
    let looked: () => void = () => undefined;
    const before = tauri.invoke.getMockImplementation();
    tauri.invoke.mockImplementation(async (command: string, args?: { sync: boolean }) => {
      if (command === "agents_look")
        await new Promise<void>((done) => {
          looked = done;
        });
      return before?.(command, args);
    });
    render(<PluginAsking />);
    const answered = sync();
    await screen.findByRole("dialog");
    await act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 100)));
    await act(async () => looked());
    await screen.findByText(t("agentsUnledTitle"));
    expect(button("agentsLeadAgain")).toHaveProperty("disabled", true);
    await press("agentsLeavePaused");
    expect(button("agentsLeadAgain")).toHaveProperty("disabled", true);
    await press("agentsLeavePaused");
    await expect(answered).resolves.toStrictEqual({ answer: "done" });
  });

  it("says done when what waits finds another dialog open, since it wrote the rest", async () => {
    round = UNLED;
    render(<div role="dialog" aria-modal="true" />);
    await expect(sync()).resolves.toStrictEqual({ answer: "done" });
  });

  it("is busy when the first dialog would come up over another", async () => {
    state = { ...LIT, consented: false, allOn: false };
    render(<div role="dialog" aria-modal="true" />);
    await expect(sync()).rejects.toMatchObject({ code: "busy" });
  });

  it("does nothing without the hand of the person, nor when Rust does not let it", async () => {
    await expect(sync(handOf(() => false))).rejects.toMatchObject({ code: "denied" });
    expect(call).not.toHaveBeenCalled();
    call.mockRejectedValue("agents-off");
    await expect(sync()).rejects.toMatchObject({ code: "agents-off" });
    expect(did()).toEqual([]);
  });

  it("stops opening the first dialog after so many noes, and still syncs once they said yes", async () => {
    state = { ...LIT, consented: false, allOn: false };
    render(<PluginAsking />);
    for (let n = 0; n < NOES_IN_A_ROW; n += 1) {
      const answered = sync();
      await screen.findByText(t("agentsFirstTitle"));
      await userEvent.keyboard("{Escape}");
      await answered;
    }
    await expect(sync()).resolves.toStrictEqual({ answer: "declined" });
    expect(screen.queryByRole("dialog")).toBeNull();
    state = LIT;
    await expect(sync()).resolves.toStrictEqual({ answer: "done" });
  });

  it("closes the first dialog when the plugin goes away", async () => {
    state = { ...LIT, consented: false, allOn: false };
    render(<PluginAsking />);
    const halt = new AbortController();
    const answered = sync(always, halt.signal);
    await screen.findByText(t("agentsFirstTitle"));
    act(() => halt.abort());
    await expect(answered).resolves.toStrictEqual({ answer: "declined" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("agents.setSync", () => {
  it.each([
    [{ on: false }, { assistant: null, on: false }],
    [
      { on: false, agent: "claude" },
      { assistant: "claude", on: false },
    ],
    [
      { on: true, agent: "codex" },
      { assistant: "codex", on: true },
    ],
  ])("turns %o with no dialog", async (args, sent) => {
    const heard = vi.fn();
    window.addEventListener(AGENTS_CHANGED, heard);
    window.addEventListener(AGENTS_BROUGHT, heard);
    render(<PluginAsking />);
    await expect(turn(args)).resolves.toStrictEqual({ answer: "done" });
    expect(tauri.invoke).toHaveBeenCalledWith("agents_turn", sent);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(heard).toHaveBeenCalledOnce();
    window.removeEventListener(AGENTS_CHANGED, heard);
    window.removeEventListener(AGENTS_BROUGHT, heard);
  });

  it.each([{ on: true }, { on: true, agent: "claude" }, { on: false, agent: "codex" }])(
    "leaves %o alone when it already is so",
    async (args) => {
      await expect(turn(args)).resolves.toStrictEqual({ answer: "done" });
      expect(did()).toEqual(["agents_state"]);
    },
  );

  it("keeps the pause of one assistant while the whole folder is paused", async () => {
    state = { ...LIT, allOn: false, assistants: [{ id: "claude", name: "Claude", on: false }] };
    await expect(turn({ on: false, agent: "claude" })).resolves.toStrictEqual({ answer: "done" });
    expect(tauri.invoke).toHaveBeenCalledWith("agents_turn", { assistant: "claude", on: false });
  });

  it.each([undefined, "claude"])(
    "turns off %s though what was said cannot be read",
    async (agent) => {
      state = { ...LIT, consented: false, unread: true };
      await expect(turn({ on: false, agent })).resolves.toStrictEqual({ answer: "done" });
      expect(tauri.invoke).toHaveBeenCalledWith("agents_turn", {
        assistant: agent ?? null,
        on: false,
      });
    },
  );

  it("opens the first dialog to resume before the first yes, and does nothing to pause", async () => {
    state = { ...LIT, consented: false, allOn: false };
    render(<PluginAsking />);
    await expect(turn({ on: false })).resolves.toStrictEqual({ answer: "done" });
    expect(did()).toEqual(["agents_state"]);

    const closed = turn({ on: true });
    await screen.findByText(t("agentsFirstTitle"));
    await userEvent.keyboard("{Escape}");
    await expect(closed).resolves.toStrictEqual({ answer: "declined" });

    const said = turn({ on: true });
    await press("agentsBringSync");
    await press("agentsDone");
    await expect(said).resolves.toStrictEqual({ answer: "done" });
    expect(did()).not.toContain("agents_turn");
  });

  it("turns on too the assistant it names, when the first yes leaves it paused", async () => {
    state = { ...LIT, consented: false, allOn: false };
    render(<PluginAsking />);
    const said = turn({ on: true, agent: "codex" });
    await press("agentsBringSync");
    await press("agentsDone");
    await expect(said).resolves.toStrictEqual({ answer: "done" });
    expect(tauri.invoke).toHaveBeenCalledWith("agents_turn", { assistant: "codex", on: true });
  });

  it("turns once for a click, and a yes to something else is none", async () => {
    const hand = oneGesture();
    hand.agreed();
    await expect(turn({ on: false }, hand)).rejects.toMatchObject({ code: "denied" });
    hand.made();
    await expect(turn({ on: false }, hand)).resolves.toStrictEqual({ answer: "done" });
    await expect(turn({ on: false }, hand)).rejects.toMatchObject({ code: "denied" });
    expect(did().filter((command) => command === "agents_turn")).toHaveLength(1);
  });

  it("touches no switch when Rust does not let it", async () => {
    call.mockRejectedValue("missing");
    await expect(turn({ on: false, agent: "nobody" })).rejects.toMatchObject({ code: "missing" });
    expect(did()).toEqual([]);
  });

  it("says failed when Tisty could not turn it", async () => {
    tauri.invoke.mockImplementation(async (command: string) => {
      if (command === "agents_state") return LIT;
      throw { code: "storeBusy" };
    });
    await expect(turn({ on: false })).rejects.toMatchObject({ code: "failed" });
  });
});
