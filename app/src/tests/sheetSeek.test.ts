import { renderHook } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { useSheetSeek } from "../ui/useSheetSeek";

const watched: Element[] = [];

beforeEach(() => {
  watched.length = 0;
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe = (one: Element) => watched.push(one);
      disconnect() {}
    },
  );
  vi.stubGlobal("requestAnimationFrame", (go: () => void) => {
    go();
    return 1;
  });
});

const seeking = () => {
  const room = document.createElement("div");
  const [card, words] = [document.createElement("iframe"), document.createElement("iframe")];
  room.append(card, words);
  document.body.append(room);
  const view = renderHook(
    ({ veiled }) =>
      useSheetSeek({
        ready: true,
        veiled,
        wanted: { current: 900 },
        marked: { current: undefined },
        scroller: () => room,
        room: { current: room },
        shown: { current: words.contentWindow },
        putting: { current: 0 },
        onSeen: () => {},
      }),
    { initialProps: { veiled: true } },
  );
  return { room, words, unveil: () => view.rerender({ veiled: false }) };
};

it("goes back to where a document was left once its card is drawn over it, and not before", () => {
  const { room, unveil } = seeking();
  expect(room.scrollTop).toBe(0);
  unveil();
  expect(room.scrollTop).toBe(900);
});

it("waits for the words to grow, and not for the card over them", () => {
  const { words, unveil } = seeking();
  unveil();
  expect(watched).toEqual([words]);
});
