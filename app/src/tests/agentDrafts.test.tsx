import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Drafted } from "../draftSettling";
import { adopt } from "../locales";
import AgentDrafts from "../ui/AgentDrafts";
import { knowAgents } from "../who";

const ipc = vi.hoisted(() => ({
  drafts: [] as unknown[],
  calls: [] as { cmd: string; args: unknown }[],
  refusal: null as unknown,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: unknown) => {
    ipc.calls.push({ cmd, args });
    if (cmd === "agents_drafts") return Promise.resolve(ipc.drafts);
    if (cmd === "agent_draft_approve" || cmd === "agent_draft_discard") {
      if (ipc.refusal) return Promise.reject(ipc.refusal);
      ipc.drafts = [];
    }
    return Promise.resolve(null);
  },
}));

const whom = (assistant: string | null, more: Partial<Drafted["whoms"][number]> = {}) => ({
  here: true,
  assistant,
  suggested: false,
  files: [{ path: "rules/style.md", text: "Spanish.\n" }],
  lands: [],
  blocked: null,
  ...more,
});

const draft = (more: Partial<Drafted> = {}): Drafted => ({
  id: "d1",
  kind: "rule",
  name: "style",
  print: "p1",
  at: "2026-12-17T10:00:00Z",
  via: "claude-code",
  fits: true,
  files: [{ path: "style", text: "Spanish.\n" }],
  hook: null,
  whoms: [whom("claude"), whom("copilot", { suggested: true })],
  ...more,
});

const SEE = "See the proposal";
const sent = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);

const opened = async () => {
  render(<AgentDrafts active />);
  await userEvent.click(await screen.findByRole("button", { name: SEE }));
  return within(screen.getByRole("dialog"));
};

const button = (name: string) =>
  within(screen.getByRole("dialog")).getByRole("button", { name }) as HTMLButtonElement;

const settled = (name: string) =>
  waitFor(() => expect(button(name).disabled).toBe(false), { timeout: 3000 });

describe("AgentDrafts", () => {
  beforeEach(() => {
    adopt("en");
    ipc.calls = [];
    ipc.drafts = [];
    ipc.refusal = null;
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
  });

  it("shows_nothing_when_no_proposal_waits", async () => {
    render(<AgentDrafts active />);
    await waitFor(() => expect(sent("agents_drafts")).toHaveLength(1));
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("names_the_assistant_as_the_rest_of_tisty_does", async () => {
    knowAgents({}, { clients: { "claude-code": "Claude Code" } });
    ipc.drafts = [draft()];
    render(<AgentDrafts active />);
    expect(await screen.findByText(/Claude Code/)).toBeTruthy();
    expect(screen.queryByText(/claude-code/)).toBeNull();
    knowAgents({});
  });

  it("asks_for_nothing_while_the_folder_is_not_agents", () => {
    ipc.drafts = [draft()];
    render(<AgentDrafts active={false} />);
    expect(ipc.calls.length).toBe(0);
  });

  it("says_one_line_for_each_and_opens_nothing_by_itself", async () => {
    ipc.drafts = [draft(), draft({ id: "d2", print: "p2", name: "tone" })];
    render(<AgentDrafts active />);
    expect(await screen.findAllByRole("button", { name: SEE })).toHaveLength(2);
    expect(screen.getByRole("status").textContent).toContain("style");
    expect(screen.getByRole("status").textContent).toContain("tone");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("opens_the_window_with_the_suggested_whom_selected", async () => {
    ipc.drafts = [draft()];
    await opened();
    const pick = screen.getByLabelText("For whom") as HTMLSelectElement;
    expect(pick.selectedOptions[0]?.textContent).toContain("(the agent suggests it)");
    expect(pick.options.length).toBe(2);
  });

  it("shows_the_front_callout_of_a_hook_and_says_approving_runs_nothing", async () => {
    ipc.drafts = [
      draft({
        kind: "hook",
        name: "guard.sh",
        hook: { event: "before-tool", tools: "shell", timeout: 30, agents: ["claude"] },
        whoms: [whom(null, { suggested: true })],
      }),
    ];
    const window = await opened();
    expect(window.getByText(/When it runs/)).toBeTruthy();
    expect(window.getByText(/approving it runs nothing/)).toBeTruthy();
  });

  it("hides_approve_when_the_place_is_blocked_and_still_lets_the_person_discard", async () => {
    ipc.drafts = [
      draft({
        whoms: [
          whom("claude", { suggested: true, blocked: { code: "agentDraftTaken", said: "Style" } }),
        ],
      }),
    ];
    const window = await opened();
    expect(window.getByText(/A document already has that place/)).toBeTruthy();
    expect(window.queryByRole("button", { name: "Approve" })).toBeNull();
    expect(button("Discard")).toBeTruthy();
  });

  it("hides_approve_for_a_proposal_that_does_not_fit", async () => {
    ipc.drafts = [draft({ fits: false, whoms: [] })];
    const window = await opened();
    expect(window.getByText(/only discard it/)).toBeTruthy();
    expect(window.queryByRole("button", { name: "Approve" })).toBeNull();
  });

  it("holds_its_buttons_until_the_window_has_been_seen", async () => {
    ipc.drafts = [draft()];
    await opened();
    expect(button("Approve").disabled).toBe(true);
    expect(button("Discard").disabled).toBe(true);
    await settled("Approve");
    expect(button("Discard").disabled).toBe(false);
  });

  it("approves_for_the_chosen_whom_and_closes", async () => {
    ipc.drafts = [draft()];
    await opened();
    await settled("Approve");
    await userEvent.click(button("Approve"));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(sent("agent_draft_approve")).toHaveLength(1);
    expect(JSON.stringify(sent("agent_draft_approve")[0].args)).toContain("copilot");
    await waitFor(() => expect(screen.queryByRole("button", { name: SEE })).toBeNull());
  });

  it("discards_without_asking_again_and_closes", async () => {
    ipc.drafts = [draft()];
    await opened();
    await settled("Discard");
    await userEvent.click(button("Discard"));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(sent("agent_draft_discard")[0].args).toEqual({ id: "d1", print: "p1" });
    await waitFor(() => expect(screen.queryByRole("button", { name: SEE })).toBeNull());
  });

  it("stays_open_and_says_why_when_it_could_not_be_done", async () => {
    ipc.drafts = [draft()];
    ipc.refusal = { code: "agentDraftChanged" };
    await opened();
    await settled("Approve");
    await userEvent.click(button("Approve"));
    expect(
      await within(screen.getByRole("dialog")).findByText(/The proposal changed or is gone/),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: SEE })).toBeTruthy();
  });

  it("closes_for_later_and_leaves_the_proposal_waiting", async () => {
    ipc.drafts = [draft()];
    await opened();
    await userEvent.click(button("Close"));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(sent("agent_draft_approve")).toHaveLength(0);
    expect(sent("agent_draft_discard")).toHaveLength(0);
    expect(screen.getByRole("button", { name: SEE })).toBeTruthy();
  });
});
