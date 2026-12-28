import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { Snapshot, Task } from "../core";
import { detailOf, type Hands } from "../detailing";
import { t } from "../locales";
import Detail from "../ui/Detail";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    if (cmd === "task_story") return Promise.resolve({ pages: [] });
    if (cmd === "task_doc_open") return Promise.resolve(null);
    return Promise.resolve([]);
  },
}));

const task: Task = {
  id: "A",
  title: "Review the change",
  status: "open",
  priority: "unset",
  order: "a0",
  tags: [],
  steps: [],
  log: [],
  reminders: [],
};

const sheet = (twins?: Record<string, string[]>) => {
  const data = { lists: [], tags: [], twins } as unknown as Snapshot;
  const hands = { data, wholes: {}, paces: {} } as unknown as Hands;
  const opened = vi.fn();
  const drawn = (
    <Detail
      {...detailOf(task, hands)}
      onOpenPart={opened}
      onCollapse={vi.fn()}
      onSettle={undefined}
    />
  );
  return { drawn, opened };
};

describe("a task two computers of one person made", () => {
  it("says so in its sheet and opens the other one", async () => {
    const { drawn, opened } = sheet({ A: ["B"], B: ["A"] });
    render(drawn);

    await userEvent.click(screen.getByRole("button", { name: t("alsoMadeThere") }));

    expect(opened).toHaveBeenCalledWith("B");
  });

  it("says it as soon as the copy arrives, with the sheet open", () => {
    const { rerender } = render(sheet().drawn);
    expect(screen.queryByText(t("alsoMadeThere"))).toBeNull();

    rerender(sheet({ A: ["B"], B: ["A"] }).drawn);

    expect(screen.queryByText(t("alsoMadeThere"))).not.toBeNull();
  });

  it("says nothing of a task when another was made twice", () => {
    render(sheet({ C: ["D"], D: ["C"] }).drawn);

    expect(screen.queryByText(t("alsoMadeThere"))).toBeNull();
  });
});
