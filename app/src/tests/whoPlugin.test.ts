import { afterEach, describe, expect, it } from "vitest";
import { setOpen } from "../plugins/kept/opened";
import { byAnother, clientNamed, hostedOn, knowAgents, signedBy, wroteWhere } from "../who";

const kanban = {
  id: "kanban-board",
  name: "Kanban",
  contributes: { commands: [], views: [], bars: [], blocks: [] },
  granted: [],
};

afterEach(() => {
  setOpen(null);
  knowAgents(undefined);
});

describe("a plugin's write in the history", () => {
  it("is signed with the plugin's name, not the mark Tisty keeps it by", () => {
    setOpen([kanban]);
    expect(clientNamed("plugin:kanban-board")).toBe("Kanban");
  });

  it("falls back to its id when the plugin is no longer open", () => {
    expect(clientNamed("plugin:kanban-board")).toBe("kanban-board");
  });

  it("is the plugin's though the person's computer signs for it", () => {
    setOpen([kanban]);
    knowAgents({}, { machines: { laptop: "Studio" }, here: "laptop" });
    const via = "plugin:kanban-board";
    expect(signedBy("laptop", via)).toContain("Kanban");
    expect(wroteWhere("laptop", via)).toContain("Kanban");
    expect(hostedOn("laptop", via)).toBeDefined();
    expect(byAnother("laptop", via)).toBe(true);

    expect(signedBy("laptop", undefined)).toBeUndefined();
    expect(wroteWhere("laptop", "codex")).toBeUndefined();
    expect(byAnother("laptop", undefined)).toBe(false);
  });

  it("leaves a client's own name as it was", () => {
    knowAgents({}, { clients: { "claude-code": "Claude Code" } });
    expect(clientNamed("claude-code")).toBe("Claude Code");
    expect(clientNamed("codex")).toBe("codex");
  });
});
