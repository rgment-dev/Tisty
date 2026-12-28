import { cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Acting } from "../commanding";
import Palette from "../ui/Palette";

const asked = vi.hoisted(() => ({ here: [] as unknown[] }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: () => Promise.resolve(null) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => undefined) }));
vi.mock("../commanding", async (real) => ({
  ...(await real<typeof import("../commanding")>()),
  actions: (acting: Acting) => {
    asked.here.push(acting.here);
    return [];
  },
}));
vi.mock("../desk", () => {
  const desk = {
    chosen: { named: "docs" },
    papers: { folders: [], docs: [] },
    data: { lists: [] },
    hands: {},
    here: "F1",
    makesIn: undefined,
    setError: () => {},
  };
  return { seeing: () => ({}), useDesk: () => desk, useDeskIfAny: () => null };
});

afterEach(cleanup);

describe("the actions of the palette", () => {
  it("make what they make where the desk says, not in the folder left open", () => {
    render(<Palette />);
    fireEvent.keyDown(window, { key: "P", code: "KeyP", ctrlKey: true, shiftKey: true });

    expect(asked.here.length).toBeGreaterThan(0);
    expect(asked.here.every((here) => here === undefined)).toBe(true);
  });
});
