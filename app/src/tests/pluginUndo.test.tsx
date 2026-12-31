import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fill, perCount, t } from "../locales";

const core = vi.hoisted(() => ({
  undo: vi.fn<(ticket: string) => Promise<void>>(),
  forget: vi.fn<(tickets: readonly string[]) => Promise<void>>(),
  heard: {} as Record<string, (event: { payload: unknown }) => void>,
}));

vi.mock("../api/plugins", async (original) => ({
  ...(await original<typeof import("../api/plugins")>()),
  pluginUndo: core.undo,
  pluginUndoForget: core.forget,
  pluginItems: () => Promise.resolve([]),
  pluginRuns: vi.fn(async () => []),
}));
vi.mock("../api/events", async (original) => ({
  ...(await original<typeof import("../api/events")>()),
  onTold: (name: string, fn: (event: { payload: unknown }) => void) => {
    core.heard[name] = fn;
    return Promise.resolve(() => {});
  },
}));

import { UNDO_FOR } from "../dropLater";
import PluginUndo from "../plugins/asking/PluginUndo";
import { type Did, letGo, offered } from "../plugins/asking/undoing";
import PluginHost from "../plugins/PluginHost";

const offer = (ticket: string, title: string, plugin = "album", did: Did = "file-kept") =>
  act(() => offered({ plugin, ticket, done: [{ did, title }] }));
const press = (name: string) => act(async () => void fireEvent.click(screen.getByText(name)));
const text = () => screen.getByRole("status").textContent ?? "";

beforeEach(() => {
  core.undo.mockReset().mockResolvedValue();
  core.forget.mockReset().mockResolvedValue();
});
afterEach(() => {
  act(() => {
    for (const plugin of ["album", "recipes"]) letGo(plugin);
  });
  cleanup();
  vi.useRealTimers();
});

describe("the notice of what a plugin did", () => {
  it("names the plugin and what pressing it undoes", async () => {
    render(<PluginUndo />);
    offer("T1", "photo.jpg");

    expect(text()).toContain(perCount("pluginDid", 1, { name: "album" }));
    expect(text()).toContain(fill("pluginDidFileKept", "photo.jpg"));

    await press(t("undoIt"));

    expect(core.undo.mock.calls).toEqual([["T1"]]);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("says how many entries went and from which document", () => {
    render(<PluginUndo />);
    const done = [{ did: "entries-gone", title: "Ideas", count: 3 }] as const;
    act(() => offered({ plugin: "album", ticket: "T1", done }));
    expect(text()).toContain(perCount("pluginDidEntriesGone", 3, { name: "Ideas" }));
  });

  it("grows into one, and undoes the last thing first", async () => {
    render(<PluginUndo />);
    for (const nth of [1, 2, 3, 4, 5]) offer(`T${nth}`, `photo ${nth}`);

    expect(screen.getAllByRole("status")).toHaveLength(1);
    expect(text()).toContain(perCount("pluginDid", 5, { name: "album" }));
    expect(text()).toContain("photo 5");
    expect(text()).not.toContain("photo 2");
    expect(text()).toContain(perCount("pluginDidMore", 2));

    await press(t("undoIt"));

    expect(core.undo.mock.calls.map(([ticket]) => ticket)).toEqual(["T5", "T4", "T3", "T2", "T1"]);
  });

  it("keeps each plugin in a notice of its own", async () => {
    render(<PluginUndo />);
    offer("T1", "photo.jpg");
    offer("T2", "Soup", "recipes", "doc-made");

    expect(screen.getAllByRole("status")).toHaveLength(2);
    await act(async () => void fireEvent.click(screen.getAllByText(t("undoIt"))[0] as HTMLElement));

    expect(core.undo.mock.calls).toEqual([["T1"]]);
    expect(text()).toContain("Soup");
  });

  it("never moves one notice under another as it grows", () => {
    render(<PluginUndo />);
    offer("T1", "Soup", "recipes", "doc-made");
    offer("T2", "photo.jpg");
    offer("T3", "Bread", "recipes", "doc-made");

    const shown = screen.getAllByRole("status").map((one) => one.textContent);
    expect(shown[0]).toContain("Bread");
    expect(shown[1]).toContain("photo.jpg");
  });

  it("says what could not be undone and why, once the rest was", async () => {
    core.undo.mockImplementation(async (ticket) => {
      if (ticket === "T2") throw { code: "undoChanged" };
    });
    render(<PluginUndo />);
    for (const nth of [1, 2, 3]) offer(`T${nth}`, `photo ${nth}`);

    await press(t("undoIt"));

    expect(core.undo).toHaveBeenCalledTimes(3);
    expect(text()).toContain(perCount("pluginDidStays", 1, { name: "album" }));
    expect(text()).toContain(t("undoChanged"));
    expect(text()).toContain("photo 2");
    expect(text()).not.toContain("photo 1");
  });

  it("keeps what arrives while it undoes, and does not undo it unasked", async () => {
    let finish = () => {};
    core.undo.mockImplementation(
      () =>
        new Promise((done) => {
          finish = done;
        }),
    );
    render(<PluginUndo />);
    offer("T1", "photo 1");
    await press(t("undoIt"));
    offer("T2", "photo 2");
    await press(t("undoIt"));
    await act(async () => finish());

    expect(core.undo.mock.calls).toEqual([["T1"]]);
    expect(text()).toContain("photo 2");
    expect(text()).not.toContain("photo 1");
  });
});

describe("the notice leaves", () => {
  it("by itself after a while, and Tisty forgets how to undo it", () => {
    vi.useFakeTimers();
    render(<PluginUndo />);
    offer("T1", "photo.jpg");

    act(() => vi.advanceTimersByTime(UNDO_FOR + 1));

    expect(screen.queryByRole("status")).toBeNull();
    expect(core.forget.mock.calls).toEqual([[["T1"]]]);
  });

  it("only once the window has been in sight long enough", () => {
    vi.useFakeTimers();
    const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    render(<PluginUndo />);
    offer("T1", "photo.jpg");

    act(() => vi.advanceTimersByTime(UNDO_FOR * 3));
    expect(screen.queryByRole("status")).not.toBeNull();

    hidden.mockReturnValue(false);
    act(() => void document.dispatchEvent(new Event("visibilitychange")));
    act(() => vi.advanceTimersByTime(UNDO_FOR + 1));
    expect(screen.queryByRole("status")).toBeNull();
    hidden.mockRestore();
  });

  it("never under the person's pointer or keys", () => {
    vi.useFakeTimers();
    render(<PluginUndo />);
    offer("T1", "photo.jpg");
    const note = screen.getByRole("status");

    fireEvent.pointerEnter(note);
    act(() => vi.advanceTimersByTime(UNDO_FOR * 3));
    expect(screen.queryByRole("status")).not.toBeNull();

    fireEvent.pointerLeave(note);
    act(() => vi.advanceTimersByTime(UNDO_FOR + 1));
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("never while the keyboard is on it, wherever the pointer goes", () => {
    vi.useFakeTimers();
    render(<PluginUndo />);
    offer("T1", "photo.jpg");
    const note = screen.getByRole("status");

    act(() => screen.getByText(t("undoIt")).focus());
    fireEvent.pointerEnter(note);
    fireEvent.pointerLeave(note);
    act(() => vi.advanceTimersByTime(UNDO_FOR * 3));

    expect(screen.queryByRole("status")).not.toBeNull();
  });

  it("only when they close it, if something could not be undone", async () => {
    core.undo.mockRejectedValue({ code: "undoChanged" });
    render(<PluginUndo />);
    offer("T1", "photo.jpg");
    await press(t("undoIt"));

    vi.useFakeTimers();
    act(() => vi.advanceTimersByTime(UNDO_FOR * 3));
    expect(screen.queryByRole("status")).not.toBeNull();

    fireEvent.click(screen.getByLabelText(t("close")));
    expect(screen.queryByRole("status")).toBeNull();
  });
});

it("shows what Rust says a plugin did", async () => {
  render(<PluginHost load={() => Promise.resolve([])} />);
  await act(async () => {});

  act(() =>
    core.heard.pluginUndoable?.({
      payload: { plugin: "album", ticket: "T1", done: [{ did: "doc-moved", title: "Trip" }] },
    }),
  );

  expect(text()).toContain(fill("pluginDidDocMoved", "Trip"));
});
