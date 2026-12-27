import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const ipc = vi.hoisted(() => ({ calls: [] as string[] }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    ipc.calls.push(cmd);
    if (cmd === "diary_policy")
      return Promise.resolve({ agents: "ask", asksFrom: null, behind: [], asks: [] });
    return Promise.resolve(null);
  },
}));

vi.mock("../ui/Page", () => ({ default: () => null }));

const fresh = async () => {
  vi.resetModules();
  const { adopt, t } = await import("../locales");
  adopt("en");
  return t;
};

const loaded = async () => {
  const t = await fresh();
  const { found, offered } = await import("../settingsRows");
  const { default: Agents } = await import("../ui/Agents");
  const { IDLE } = await import("../ui/working");
  const { knownFor } = await import("./knownFor");
  render(
    <Agents
      busy={IDLE}
      quietly={() => {}}
      tell={() => {}}
      fail={() => {}}
      known={knownFor()}
      sent="door"
    />,
  );
  const hits = found(t("agentsDiary")).map((one) => one.id);
  return { t, offered: offered("diaryReach"), hits };
};

beforeEach(() => {
  ipc.calls = [];
});

describe("the diary's card in Settings", () => {
  it("is drawn and found", async () => {
    const { t, offered, hits } = await loaded();
    await waitFor(() =>
      expect(screen.getByRole("radiogroup", { name: t("agentsDiary") })).toBeTruthy(),
    );
    expect(offered).toBe(true);
    expect(hits).toContain("diaryReach");
  });
});
