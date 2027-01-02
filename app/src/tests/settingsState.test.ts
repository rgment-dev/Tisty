import { beforeEach, expect, it, vi } from "vitest";
import { skillsFor, wiredOne } from "./knownFor";

const here = vi.hoisted(() => ({ call: vi.fn(), watched: vi.fn(), skills: vi.fn() }));
vi.mock("../plugins/kept/called", () => ({ called: here.call }));
vi.mock("../agentsSync", async (original) => ({
  ...(await original<typeof import("../agentsSync")>()),
  tistySkills: here.skills,
}));
vi.mock("../core", async (original) => ({
  ...(await original<typeof import("../core")>()),
  watchedAgents: here.watched,
  wiringKnown: async () => [],
}));

const { doorOf } = await import("../plugins/door/methods");
const checked = async (section: string) => doorOf("acme", "settings.check")?.run({ section });

const codex = (ran: string | null) =>
  wiredOne("codex", { wired: true, hooks: { on: true, at: "/h/.codex/hooks.json", ran } });
const watches = (...seen: ReturnType<typeof codex>[]) =>
  here.watched.mockResolvedValue({ agent: { on: true, called: "espino 3" }, seen });

beforeEach(() => {
  here.call.mockReset().mockResolvedValue({ state: null });
  here.skills.mockReset().mockResolvedValue(skillsFor({ on: true }));
  watches();
});

it("says how what Tisty adds to the agents stands", async () => {
  expect(await checked("agents")).toEqual({ state: "on" });
});

it("waits for the person only until they approved the hooks", async () => {
  watches(codex(null));
  expect(await checked("agents")).toEqual({ state: "asks" });

  watches(codex("2026-12-30T10:00:00Z"));
  expect(await checked("agents")).toEqual({ state: "on" });
});

it("is refused when the agents cannot be read, where agents.check goes on", async () => {
  here.skills.mockRejectedValue("storage");

  await expect(checked("agents")).rejects.toMatchObject({ code: "failed" });
  here.call.mockResolvedValue({ folder: null });
  expect(await doorOf("acme", "agents.check")?.run({})).toEqual({ folder: null, own: null });
});

it("gives any other section as Rust says it", async () => {
  here.call.mockResolvedValue({ state: "off" });
  expect(await checked("notices")).toEqual({ state: "off" });
});

it("needs its own permission", () => {
  expect(doorOf("acme", "settings.check")?.permission).toBe("settings.state");
});
