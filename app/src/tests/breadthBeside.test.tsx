import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import {
  sideWidth,
  unwiden,
  useAccompanied,
  useBreadth,
  useCompanionRoom,
  useLeavesRoom,
  useRoomFor,
} from "../breadth";
import { MIDDLE_FROM } from "../layout";

function Window({ stands, need = 0 }: { stands: boolean; need?: number }) {
  useAccompanied(stands);
  useRoomFor(need);
  const room = useCompanionRoom();
  const leaves = useLeavesRoom(need);
  const side = sideWidth(useBreadth(), false);
  return <output>{`${room} ${side} ${leaves}`}</output>;
}

const shown = () => {
  const [room, side, leaves] = (screen.getByRole("status").textContent ?? "").split(" ");
  return { room: Number(room), side: Number(side), leaves: leaves === "true" };
};

const across = window.innerWidth;
const resize = (to: number) =>
  act(() => {
    Object.defineProperty(window, "innerWidth", {
      value: to,
      configurable: true,
      writable: true,
    });
    window.dispatchEvent(new Event("resize"));
  });

afterEach(() => {
  cleanup();
  resize(across);
  render(<Window stands={false} />);
  act(() => unwiden());
  cleanup();
});

describe("the room a view that stands beside takes", () => {
  it.each([
    [900, 320],
    [1200, 320],
    [1220, 340],
    [1440, 360],
    [1920, 360],
  ])("takes of a window %i wide exactly %i", (wide, room) => {
    resize(wide);
    render(<Window stands />);

    expect(shown().room).toBe(room);
  });

  it("takes nothing until one stands, and gives it all back once closed", () => {
    resize(1440);
    const { rerender } = render(<Window stands={false} />);
    expect(shown().room).toBe(0);

    rerender(<Window stands />);
    expect(shown().room).toBe(360);

    rerender(<Window stands={false} />);
    expect(shown().room).toBe(0);
  });

  it.each([
    [1200, 304, MIDDLE_FROM],
    [1200, 304, 884],
    [1440, 304, 884],
    [1440, 304, 1100],
  ])("leaves the sidebar as it was in a window %i wide", (wide, side, need) => {
    resize(wide);
    const { rerender } = render(<Window stands={false} need={need} />);
    const before = shown();
    expect(before.side).toBe(side);

    rerender(<Window stands need={need} />);

    expect(shown()).toEqual({ ...before, room: wide === 1200 ? 320 : 360 });
  });
});
