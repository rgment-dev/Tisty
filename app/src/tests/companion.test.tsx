import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

const desk = vi.hoisted(() => ({ now: {} as Record<string, unknown> }));

vi.mock("../desk", async (real) => ({
  ...(await real<typeof import("../desk")>()),
  useDesk: () => desk.now,
}));
vi.mock("../plugins/running/PluginStage", () => ({
  default: ({
    plugin,
    view,
    near,
    beside,
    onGone,
  }: {
    plugin: string;
    view: string;
    near?: string;
    beside?: boolean;
    onGone: () => void;
  }) => (
    <button type="button" data-testid="stage" onClick={onGone}>
      {[plugin, view, near, String(beside)].join(" ")}
    </button>
  ),
}));

import type { Snapshot } from "../core";
import { deskOf } from "../desk";
import { focused, focusTo } from "../focusing";
import { setOpen } from "../plugins/kept/opened";
import Companion from "../ui/Companion";
import type { Chosen } from "../views";

const viewer: OpenPlugin = {
  id: "viewer",
  name: "Viewer",
  contributes: {
    commands: [],
    views: [{ id: "main", title: "Main", icon: "puzzle", entry: "ui/view.html" }],
    bars: [],
    blocks: [],
  },
  granted: ["ui.views"],
};

const main = { plugin: "viewer", view: "main" };
const other = { plugin: "viewer", view: "other" };

const stand = (chosen: Chosen, selected?: string) => {
  const given: Record<string, unknown> = {
    query: "",
    renaming: null,
    tight: false,
    error: null,
    selected,
    mode: "side",
    chosen,
    found: null,
    docRoom: 1272,
    afoot: false,
    carries: { current: null },
    papers: { folders: [], docs: [] },
    board: null,
    showing: null,
    held: undefined,
    acted: { current: null },
    greet: false,
    leaving: false,
    torn: false,
    asked: false,
    parcels: { asking: false },
    asking: false,
    marking: false,
    companion: null,
  };
  const spies = new Map<string, ReturnType<typeof vi.fn>>();
  const spy = (key: string) => {
    const one = spies.get(key) ?? vi.fn();
    spies.set(key, one);
    return one;
  };
  const state = new Proxy(given, {
    get: (target, key: string) => (key in target ? target[key] : spy(key)),
  });
  const data = { tasks: [] } as unknown as Snapshot;
  return { desk: deskOf(state as unknown as Parameters<typeof deskOf>[0], data), spy };
};

type Update = (was: unknown) => unknown;

const updated = (spy: ReturnType<typeof vi.fn>): Update => {
  expect(spy).toHaveBeenCalledOnce();
  return spy.mock.calls[0][0] as Update;
};

beforeEach(() => setOpen([viewer]));
afterEach(() => {
  cleanup();
  setOpen(null);
});

describe("asking for a view beside", () => {
  it("puts it beside and leaves the front as it was", () => {
    const { desk, spy } = stand({ named: "docs", doc: "a.md" });

    desk.accompany(main);

    expect(updated(spy("setCompanion"))(null)).toEqual(main);
    expect(spy("setChosen")).not.toHaveBeenCalled();
  });

  it("leaves focus mode, where no view stands beside", () => {
    focusTo(true);

    stand({ named: "docs", doc: "a.md" }).desk.accompany(main);

    expect(focused()).toBe(false);
  });

  it("moves the view in front to the side and goes back to what was there before", () => {
    const before: Chosen = { named: "docs", doc: "a.md" };
    const { desk, spy } = stand({ named: "plugin", ...main, before, besideTask: "t1" });

    desk.accompany(main);

    expect(updated(spy("setCompanion"))(null)).toEqual(main);
    expect(spy("setChosen")).toHaveBeenCalledExactlyOnceWith(before);
    expect(spy("setSelected")).toHaveBeenCalledExactlyOnceWith("t1");
  });

  it("replaces the one beside with another, and keeps the same one as it is", () => {
    const { desk, spy } = stand({ named: "tasks" });

    desk.accompany(other);

    const update = updated(spy("setCompanion"));
    expect(update(main)).toEqual(other);
    const same = { ...other };
    expect(update(same)).toBe(same);
  });

  it("closes the one beside when the same view is opened in front", () => {
    const { desk, spy } = stand({ named: "tasks" });

    desk.choose({ named: "plugin", ...main });

    const update = updated(spy("setCompanion"));
    expect(update(main)).toBeNull();
    expect(update(other)).toBe(other);
    expect(update(null)).toBeNull();
  });

  it.each([
    [{ named: "docs", doc: "a.md" } as Chosen, undefined, "a.md"],
    [{ named: "docs", doc: "a.md" } as Chosen, "t1", "t1"],
    [{ named: "tasks" } as Chosen, undefined, undefined],
  ])("has next to it what is open in %j with %s selected", (chosen, selected, near) => {
    expect(stand(chosen, selected).desk.near).toBe(near);
  });
});

describe("the column of a view that stands beside", () => {
  const shut = vi.fn();
  const shows = (companion: typeof main | null) => {
    shut.mockReset();
    desk.now = { companion, setCompanion: shut, near: "a.md" };
    return render(<Companion />);
  };

  it("is not there while nothing stands beside", () => {
    expect(shows(null).container.firstChild).toBeNull();
  });

  it("shows the view's title and its stage beside what is open", () => {
    shows(main);

    expect(screen.getByText("Main")).toBeTruthy();
    expect(screen.getByTestId("stage").textContent).toBe("viewer main a.md true");
  });

  it.each([undefined, "reviewedToChangeTisty"] as const)(
    "says whose it is, wherever the plugin came from (%s)",
    (provenance) => {
      setOpen([{ ...viewer, provenance }]);
      shows(main);

      expect(screen.getByText("Main")).toBeTruthy();
      expect(screen.getByText("Viewer")).toBeTruthy();
    },
  );

  it("says once a name that the view and its plugin share", () => {
    setOpen([{ ...viewer, name: "Main" }]);
    shows(main);

    expect(screen.getAllByText("Main")).toHaveLength(1);
  });

  it("is closed by its own button", () => {
    shows(main);

    fireEvent.click(screen.getByRole("button", { name: "Close this view" }));

    expect(shut).toHaveBeenCalledExactlyOnceWith(null);
  });

  it("is closed when its stage is gone", () => {
    shows(main);

    fireEvent.click(screen.getByTestId("stage"));

    expect(shut).toHaveBeenCalledExactlyOnceWith(null);
  });
});
