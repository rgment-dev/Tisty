import { act, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Folded, Papers } from "../core";

const ipc = vi.hoisted(() => ({
  calls: [] as string[],
  kept: async (): Promise<unknown> => true,
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => undefined) }));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string) => {
    ipc.calls.push(cmd);
    switch (cmd) {
      case "agents_kept":
        return ipc.kept();
      case "officials_went":
        return ["agents"];
      case "plugins_open":
      case "plugin_sheet_choose":
      case "plugin_trees":
        return [];
      case "agents_round":
        return { told: [], both: [], loose: [], unled: [] };
      default:
        return null;
    }
  },
}));

const folder: Folded = {
  id: "agents",
  name: "AGENTS",
  parent: null,
  icon: "robot",
  holds: 1,
  archived: false,
  away: false,
};
vi.mock("../desk", () => ({
  useDesk: () => ({
    papers: { folders: [folder], docs: [] } as unknown as Papers,
    here: null,
    setHere: vi.fn(),
    papersChanged: vi.fn(),
    setError: vi.fn(),
  }),
}));

import { agentsWork, tellAgentsWork } from "../plugins/kept/agentsWork";
import { seeAgentsWork } from "../plugins/kept/seeingAgentsWork";
import { chooseSheet, FOLDER } from "../plugins/kept/sheets";
import { reopened } from "../plugins/running/health";
import { tellWent, wentNow } from "../plugins/running/went";
import AgentsKeeper from "../ui/AgentsKeeper";

const asked = (cmd: string) => ipc.calls.filter((one) => one === cmd).length;

beforeEach(() => {
  ipc.calls = [];
  ipc.kept = async () => true;
  tellAgentsWork(true);
});

afterEach(() => {
  tellAgentsWork(true);
  tellWent([]);
});

describe("whether Tisty works with the files of the agents", () => {
  it("is what Rust says, asked again each time the plugins open", async () => {
    ipc.kept = async () => false;
    await reopened();
    await waitFor(() => expect(agentsWork()).toBe(false));

    ipc.kept = async () => true;
    await reopened();
    await waitFor(() => expect(agentsWork()).toBe(true));
    expect(wentNow()).toContain("agents");
  });

  it("stays as it was while Rust does not answer", async () => {
    tellAgentsWork(false);
    ipc.kept = async () => {
      throw new Error("no");
    };
    await seeAgentsWork();
    expect(agentsWork()).toBe(false);

    ipc.kept = async () => null;
    await seeAgentsWork();
    expect(agentsWork()).toBe(false);
  });

  it("takes only the last answer asked for", async () => {
    let late: (said: boolean) => void = () => undefined;
    ipc.kept = () =>
      new Promise((done) => {
        late = done;
      });
    const first = seeAgentsWork();
    await Promise.resolve();
    ipc.kept = async () => false;
    await seeAgentsWork();
    late(true);
    await first;
    expect(agentsWork()).toBe(false);
  });

  it("rounds once the person chose another plugin for the folder, with Agents still off", async () => {
    ipc.kept = async () => false;
    tellWent(["agents"]);
    await seeAgentsWork();
    render(<AgentsKeeper />);
    await act(() => new Promise((done) => setTimeout(done, 1_000)));
    expect(asked("agents_round")).toBe(0);

    ipc.kept = async () => true;
    await act(() => chooseSheet(FOLDER, "board"));
    await waitFor(() => expect(asked("agents_round")).toBe(1), { timeout: 2_000 });
  });

  it("is not asked for again when the person chooses for a type of document", async () => {
    await chooseSheet("diary", "board");
    expect(asked("agents_kept")).toBe(0);
  });
});
