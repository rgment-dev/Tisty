import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AGENTS_CHANGED } from "../agentsSync";
import type { LedLine } from "../api/agentLeads";
import { adopt } from "../locales";
import GeminiLines from "../ui/GeminiLines";

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: unknown }[],
  answer: (_cmd: string): Promise<unknown> => Promise.resolve([]),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: unknown) => {
    ipc.calls.push({ cmd, args });
    return ipc.answer(cmd);
  },
}));

const at = "C:\\Users\\me\\.gemini\\GEMINI.md";
const tone: LedLine = { line: "@shared-tone.md", at, gone: false };
const old: LedLine = { line: "@tisty-rules.md", at, gone: true };

const shown = () => {
  const fail = vi.fn();
  const { container } = render(<GeminiLines held={false} fail={fail} />);
  return { fail, container };
};

beforeEach(() => {
  adopt("en");
  ipc.calls = [];
});

describe("Tisty's lines in Gemini's file", () => {
  it("shows nothing when there is none", async () => {
    ipc.answer = () => Promise.resolve([]);
    const { container } = shown();
    await waitFor(() => expect(ipc.calls).toHaveLength(1));
    expect(container.textContent).toBe("");
  });

  it("tells each line with its file, and which one loads nothing", async () => {
    ipc.answer = () => Promise.resolve([tone, old]);
    const { container } = shown();
    await screen.findByRole("button", { name: "Remove @shared-tone.md" });
    expect(container.textContent).toContain(at);
    expect(container.textContent).toContain("@shared-tone.mdWithout it, Gemini stops");
    expect(container.textContent).toContain("@tisty-rules.mdThe file it names is no longer there");
  });

  it("takes out that line alone and tells the other windows of agents", async () => {
    ipc.answer = (cmd) => Promise.resolve(cmd === "agents_lead_out" ? [tone] : [tone, old]);
    shown();
    const moved = vi.fn();
    const out = await screen.findByRole("button", { name: "Remove @tisty-rules.md" });
    window.addEventListener(AGENTS_CHANGED, moved);
    ipc.answer = () => Promise.resolve([tone]);
    await userEvent.click(out);
    await waitFor(() => expect(screen.queryByText("@tisty-rules.md")).toBeNull());
    window.removeEventListener(AGENTS_CHANGED, moved);
    expect(ipc.calls).toContainEqual({
      cmd: "agents_lead_out",
      args: { line: "@tisty-rules.md" },
    });
    expect(screen.getByRole("button", { name: "Remove @shared-tone.md" })).toBeTruthy();
    expect(moved).toHaveBeenCalledOnce();
  });

  it("keeps the line and says why when it cannot be taken out", async () => {
    ipc.answer = (cmd) =>
      cmd === "agents_lead_out" ? Promise.reject("it is a link") : Promise.resolve([tone]);
    const { fail } = shown();
    await userEvent.click(await screen.findByRole("button", { name: "Remove @shared-tone.md" }));
    await waitFor(() =>
      expect(fail).toHaveBeenCalledWith(expect.objectContaining({ card: "wiring" })),
    );
    expect(screen.getByRole("button", { name: "Remove @shared-tone.md" })).toBeTruthy();
  });

  it("reads them again when something of the agents changes", async () => {
    ipc.answer = () => Promise.resolve([]);
    shown();
    await waitFor(() => expect(ipc.calls).toHaveLength(1));
    ipc.answer = () => Promise.resolve([tone]);
    act(() => void window.dispatchEvent(new Event(AGENTS_CHANGED)));
    expect(await screen.findByRole("button", { name: "Remove @shared-tone.md" })).toBeTruthy();
  });
});
