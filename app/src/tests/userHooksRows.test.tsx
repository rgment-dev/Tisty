import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { Wired } from "../core";
import { TistyOwnRow } from "../ui/TistyOwn";

vi.mock("@tauri-apps/api/core", () => ({ invoke: () => Promise.resolve(null) }));

const agent = (id: string, name: string, more: Partial<Wired> = {}): Wired => ({
  id,
  name,
  at: `/home/${id}`,
  wired: true,
  astray: false,
  maybe: false,
  byHand: false,
  manual: { file: `${id}.json`, snippet: "{}" },
  hooks: { on: true, at: `/home/${id}/hooks.json` },
  ...more,
});

describe("the row of Tisty's own skills and hooks", () => {
  it("is one row whatever the agents are, with no Codex approval line", () => {
    render(
      <ul>
        <TistyOwnRow
          agents={[agent("claude", "Claude"), agent("codex", "Codex")]}
          depth={0}
          step={12}
          onHooks={vi.fn()}
        />
      </ul>,
    );
    expect(screen.getAllByRole("button")).toHaveLength(1);
    expect(screen.queryByText("Approve it in Codex with /hooks")).toBeNull();
  });
});
