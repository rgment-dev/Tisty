import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { adopt } from "../locales";
import { AddMenu, AgentHeading } from "../ui/AgentGroupRows";

const rowOf = (key: string) => ({ "data-row": key }) as never;

beforeEach(() => adopt("en"));

const added = (keys: readonly string[], onPick = vi.fn()) =>
  render(
    <AddMenu
      label="New rule"
      rowKey="rules:new"
      rowOf={rowOf}
      choices={keys.map((key) => ({ key, label: key, onPick: () => onPick(key) }))}
    />,
  );

describe("the plus with options", () => {
  it("goes straight to the only choice", () => {
    const onPick = vi.fn();
    added(["Codex"], onPick);
    const plus = screen.getByRole("button", { name: "New rule" });
    expect(plus.getAttribute("data-row")).toBe("rules:new");
    fireEvent.click(plus);
    expect(onPick).toHaveBeenCalledExactlyOnceWith("Codex");
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("opens a menu of them by name when there are several, and picks one", async () => {
    const onPick = vi.fn();
    added(["Claude", "Codex"], onPick);
    fireEvent.click(screen.getByRole("button", { name: "New rule" }));
    expect(onPick).not.toHaveBeenCalled();
    await screen.findByRole("menu", { name: "New rule" });
    expect(screen.getAllByRole("menuitem").map((one) => one.textContent)).toEqual([
      "Claude",
      "Codex",
    ]);
    fireEvent.click(screen.getByRole("menuitem", { name: "Codex" }));
    expect(onPick).toHaveBeenCalledExactlyOnceWith("Codex");
  });
});

describe("the heading of an agent", () => {
  it("is a name and not a row", () => {
    render(
      <ul>
        <AgentHeading named="Codex" depth={1} step={12} />
      </ul>,
    );
    const sub = screen.getByText("Codex").closest("li") as HTMLElement;
    expect(sub.closest("[data-row]")).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();
  });
});
