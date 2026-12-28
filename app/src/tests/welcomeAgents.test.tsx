import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { adopt, t } from "../locales";
import WelcomeAgents from "../ui/WelcomeAgents";

const core = vi.hoisted(() => ({ assistants: [] as { id: string; name: string }[] }));
vi.mock("../agentsSync", async (real) => ({
  ...(await real<typeof import("../agentsSync")>()),
  agentsState: () => Promise.resolve({ assistants: core.assistants }),
  tistySkills: () => Promise.resolve(null),
}));
vi.mock("../core", async (real) => ({
  ...(await real<typeof import("../core")>()),
  seenAgents: () => Promise.resolve([]),
}));

beforeEach(() => adopt("es"));

describe("the welcome, before the person answers about agents", () => {
  it.each([
    ["with none here", [], "welcomeAgentsNone"],
    ["with one here", [{ id: "codex", name: "Codex" }], "welcomeAgentsFound"],
  ] as const)("says what no leaves open and where it is closed, %s", async (_, found, seen) => {
    core.assistants = [...found];
    render(<WelcomeAgents at={0} steps={["agents"]} onDone={() => {}} />);
    await screen.findByText(t(seen));

    expect(screen.getByText(t("welcomeAgentsIfNot"), { exact: false })).toBeTruthy();
    expect(screen.getByRole("button", { name: t("welcomeAgentsNo") })).toBeTruthy();
  });
});
