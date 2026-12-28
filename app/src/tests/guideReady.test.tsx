import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

const heard = vi.hoisted(() => new Map<string, (said: { payload: unknown }) => void>());
vi.mock("../api/events", () => ({
  onTold: async (word: string, then: (said: { payload: unknown }) => void) => {
    heard.set(word, then);
    return () => heard.delete(word);
  },
}));

import { t } from "../locales";
import GuideReady from "../ui/GuideReady";

const told = async (paper: string) => {
  await vi.waitFor(() => expect(heard.has("guideReady")).toBe(true));
  act(() => heard.get("guideReady")?.({ payload: paper }));
};

describe("the guide written after the welcome", () => {
  afterEach(cleanup);

  it("says nothing until the guide is in", () => {
    render(<GuideReady onReady={vi.fn()} onOpen={vi.fn()} />);

    expect(screen.queryByText(t("guideReady"))).toBeNull();
  });

  it("says it is ready, has the library look again, and opens it only when asked", async () => {
    const ready = vi.fn();
    const open = vi.fn();
    render(<GuideReady onReady={ready} onOpen={open} />);

    await told("guide-0001");

    expect(await screen.findByText(t("guideReady"))).toBeTruthy();
    expect(ready).toHaveBeenCalledTimes(1);
    expect(open, "never opened under the person").not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: t("guideReadyOpen") }));
    expect(open).toHaveBeenCalledWith("guide-0001");
    expect(screen.queryByText(t("guideReady"))).toBeNull();
  });

  it("goes away when put off, opening nothing", async () => {
    const open = vi.fn();
    render(<GuideReady onReady={vi.fn()} onOpen={open} />);
    await told("guide-0001");

    await userEvent.click(await screen.findByRole("button", { name: t("guideReadyLater") }));

    expect(screen.queryByText(t("guideReady"))).toBeNull();
    expect(open).not.toHaveBeenCalled();
  });

  const seen = (place = "tasks", more = {}) => {
    const open = vi.fn();
    const drawn = (at: string, extra = {}) => (
      <GuideReady arrived place={at} onReady={vi.fn()} onOpen={open} {...more} {...extra} />
    );
    const view = render(drawn(place));
    return { open, again: (at: string, extra = {}) => view.rerender(drawn(at, extra)) };
  };

  it("opens by itself for who has just come in for the first time, and says nothing", async () => {
    const { open } = seen();
    await told("guide-0001");

    expect(open).toHaveBeenCalledTimes(1);
    expect(open).toHaveBeenCalledWith("guide-0001");
    expect(screen.queryByText(t("guideReady"))).toBeNull();
  });

  it("opens for who only pressed on nothing", async () => {
    const { open } = seen();
    act(() => document.body.click());
    await told("guide-0001");

    expect(open).toHaveBeenCalledTimes(1);
  });

  it("waits for the welcome to be over, and opens then", async () => {
    const { open, again } = seen("tasks", { held: true, arrived: false });
    await told("guide-0001");
    expect(screen.queryByText(t("guideReady"))).toBeNull();
    expect(open).not.toHaveBeenCalled();

    again("tasks", { held: false, arrived: true });

    expect(open).toHaveBeenCalledTimes(1);
  });

  it("leaves in front a document that was opened under the welcome", async () => {
    const { open, again } = seen("tasks", { held: true, arrived: false });
    again("a copy", { held: true, arrived: false });
    await told("guide-0001");

    again("a copy", { held: false, arrived: true });

    expect(open).not.toHaveBeenCalled();
    await userEvent.click(await screen.findByRole("button", { name: t("guideReadyLater") }));
  });

  it.each([
    ["went elsewhere", (again: (at: string) => void) => again("calendar")],
    [
      "pressed something",
      () => {
        const button = document.body.appendChild(document.createElement("button"));
        button.click();
        button.remove();
      },
    ],
    ["began to write", () => document.body.dispatchEvent(new Event("input", { bubbles: true }))],
    [
      "has something open over the window",
      () => {
        const over = document.createElement("div");
        over.setAttribute("role", "dialog");
        document.body.append(over);
      },
    ],
  ])("only tells who %s meanwhile", async (_, meanwhile) => {
    const { open, again } = seen();
    act(() => meanwhile(again));
    await told("guide-0001");

    expect(await screen.findByText(t("guideReady"))).toBeTruthy();
    expect(open).not.toHaveBeenCalled();
    document.querySelector("body > [role=dialog]")?.remove();
    await userEvent.click(screen.getByRole("button", { name: t("guideReadyLater") }));
  });

  it("is still told after the window is drawn anew", async () => {
    const first = render(<GuideReady onReady={vi.fn()} onOpen={vi.fn()} />);
    await told("guide-0001");
    first.unmount();

    render(<GuideReady onReady={vi.fn()} onOpen={vi.fn()} />);

    expect(screen.getByText(t("guideReady"))).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: t("guideReadyLater") }));
  });
});
