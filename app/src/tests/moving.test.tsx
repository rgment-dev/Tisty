import { act, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { weigh } from "../format";
import { adopt, fill, t } from "../locales";
import Moving from "../Moving";

const bus = vi.hoisted(() => ({
  heard: new Map<string, ((said: { payload: unknown }) => void)[]>(),
  fronted: vi.fn(() => Promise.resolve()),
  show: vi.fn(() => Promise.resolve()),
}));

vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ show: bus.show }) }));
vi.mock("../api/app", () => ({ windowFronted: bus.fronted }));

vi.mock("@tauri-apps/api/event", () => ({
  listen: (named: string, fn: (said: { payload: unknown }) => void) => {
    bus.heard.set(named, [...(bus.heard.get(named) ?? []), fn]);
    return Promise.resolve(() => {});
  },
}));

const told = (payload: unknown) => {
  for (const fn of bus.heard.get("moving") ?? []) fn({ payload });
};

beforeEach(() => {
  bus.heard.clear();
  bus.fronted.mockClear();
  bus.show.mockClear();
});

describe("the window that shows the store moving", () => {
  it("says it is getting ready before the first word arrives", () => {
    render(<Moving />);

    expect(screen.getByText(t("movingTitle"))).toBeTruthy();
    expect(screen.getByText(t("movingStarting"))).toBeTruthy();
  });

  it("says how much has been carried and fills the bar to match", () => {
    render(<Moving />);

    act(() => told({ done: 1024 * 1024, whole: 4 * 1024 * 1024 }));

    expect(
      screen.getByText(fill("movingAlong", weigh(1024 * 1024), weigh(4 * 1024 * 1024))),
    ).toBeTruthy();
    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("25");
  });

  it("never overfills the bar when the count runs past what was weighed", () => {
    render(<Moving />);

    act(() => told({ done: 10, whole: 5 }));

    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("100");
  });
});

describe("the language of the moving window", () => {
  it("speaks the language chosen in Tisty, not the system's", () => {
    window.history.pushState({}, "", "/?locale=es");
    render(<Moving />);

    expect(screen.getByText("Llevando tus datos a un lugar más seguro")).toBeTruthy();
    window.history.pushState({}, "", "/");
    adopt("en");
  });
});

describe("the window that shows a long history being read", () => {
  it("says so in its language, with a bar that promises no measure", () => {
    window.history.pushState({}, "", "/?locale=es&reading");
    render(<Moving />);

    expect(screen.getByRole("heading").textContent).toBe("Preparando tu historia…");
    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBeNull();
    window.history.pushState({}, "", "/");
    adopt("en");
  });

  it("shows its window once drawn, unless the start keeps out of sight", () => {
    window.history.pushState({}, "", "/?locale=en&reading");
    render(<Moving />).unmount();
    expect(bus.fronted).not.toHaveBeenCalled();

    window.history.pushState({}, "", "/?locale=en&reading&seen&front");
    render(<Moving />).unmount();
    expect(bus.fronted).toHaveBeenCalledTimes(1);
    expect(bus.show).not.toHaveBeenCalled();
    window.history.pushState({}, "", "/");
  });

  it("only shows its window, and never over the one in use, in a start with the computer", () => {
    window.history.pushState({}, "", "/?locale=en&seen");
    render(<Moving />);
    expect(bus.show).toHaveBeenCalledTimes(1);
    expect(bus.fronted).not.toHaveBeenCalled();
    window.history.pushState({}, "", "/");
  });
});
