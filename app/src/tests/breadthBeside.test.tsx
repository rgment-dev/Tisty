import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import {
  RAIL,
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

  it("does not fold the sidebar for a plain document in a window 1200 wide", () => {
    resize(1200);
    render(<Window stands need={MIDDLE_FROM} />);

    expect(MIDDLE_FROM).toBe(560);
    expect(shown()).toEqual({ room: 320, side: 304, leaves: true });
  });

  it("counts what it takes when the sidebar has to give way", () => {
    resize(1200);
    const { rerender } = render(<Window stands={false} need={884} />);
    expect(shown().side).toBe(304);

    rerender(<Window stands need={884} />);
    expect(shown()).toEqual({ room: 320, side: 304, leaves: false });

    rerender(<Window stands={false} need={884} />);
    resize(1440);
    expect(shown().side).toBe(304);
    rerender(<Window stands need={884} />);
    expect(shown()).toEqual({ room: 360, side: RAIL, leaves: false });
  });
});
