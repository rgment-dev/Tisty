import { beforeEach, expect, it, vi } from "vitest";
import { skillsFor } from "./knownFor";

const rust = vi.hoisted(() => ({ call: vi.fn() }));
vi.mock("../plugins/kept/called", () => ({ called: rust.call }));
vi.mock("../agentsSync", async (original) => ({
  ...(await original<typeof import("../agentsSync")>()),
  tistySkills: async () => skillsFor({ on: true }),
}));
vi.mock("../core", async (original) => ({
  ...(await original<typeof import("../core")>()),
  agentState: async () => ({ on: true }),
  wiringKnown: async () => [],
}));

const { doorOf } = await import("../plugins/door/methods");
const checked = (section: string) => doorOf("acme", "settings.check")?.run({ section });

beforeEach(() => rust.call.mockReset());

it("says how what Tisty adds to the agents stands, and nothing else of them", async () => {
  rust.call.mockResolvedValue({ state: null });
  expect(await checked("agents")).toEqual({ state: "on" });
});

it("gives any other section as Rust says it", async () => {
  rust.call.mockResolvedValue({ state: "off" });
  expect(await checked("notices")).toEqual({ state: "off" });
});

it("needs its own permission", () => {
  expect(doorOf("acme", "settings.check")?.permission).toBe("settings.state");
});
