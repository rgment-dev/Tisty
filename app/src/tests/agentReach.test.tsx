import { beforeEach, describe, expect, it } from "vitest";
import { AGENTS_ICON, AGENTS_NAME, folderShown } from "../agentsSync";
import type { Folded } from "../core";
import { adopt } from "../locales";

const folder = (
  id: string,
  name: string,
  parent: string | null,
  more: Partial<Folded> = {},
): Folded => ({
  id,
  name,
  parent,
  icon: null,
  color: null,
  holds: 0,
  archived: false,
  away: false,
  ...more,
});

const CLAUDE = folder("C", "Claude", "A", { holds: 1 });
const FOLDERS = [
  folder("A", AGENTS_NAME, null, { icon: AGENTS_ICON }),
  folder("G", "Global", "A", { holds: 3 }),
  CLAUDE,
];

beforeEach(() => adopt("en"));

describe("how the folder of all computers reads", () => {
  const global = folder("G", "Global", "A");

  it("says all your computers for Global under Agents, in both languages", () => {
    expect(folderShown(global, FOLDERS)).toBe("All your computers");
    adopt("es");
    expect(folderShown(global, FOLDERS)).toBe("Todos tus equipos");
  });

  it("keeps Global without the folders, and any other folder by its own name", () => {
    expect(folderShown(global)).toBe("Global");
    expect(folderShown(CLAUDE, FOLDERS)).toBe("Claude");
    expect(folderShown(folder("x", "Global", null), FOLDERS)).toBe("Global");
    expect(folderShown(folder("y", "Global", "other"), FOLDERS)).toBe("Global");
  });
});
