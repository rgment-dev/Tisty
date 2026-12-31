import { expect, it, vi } from "vitest";

vi.mock("../api/plugins", () => ({}));

const { held } = await import("../plugins/running/health");
const { hasPlayer, lendsPlayer } = await import("../plugins/kept/players");

it("forgets the players of a plugin once its last frame closes", () => {
  const [one, other] = [held("diary", () => {}), held("diary", () => {})];
  lendsPlayer("diary");
  lendsPlayer("ideas");
  one();
  expect(hasPlayer("diary")).toBe(true);
  other();
  expect(hasPlayer("diary")).toBe(false);
  expect(hasPlayer("ideas")).toBe(true);
});
