import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { askHistory, useHistoryAsked } from "../historyAsked";
import { useEarlier } from "../ui/useEarlier";

let now = 0;

beforeEach(() => {
  now = 0;
  vi.spyOn(performance, "now").mockImplementation(() => now);
});

afterEach(() => vi.restoreAllMocks());

const watching = (first: string | undefined) => {
  const show = vi.fn();
  const hook = renderHook((open: string | undefined) => useHistoryAsked(open, show), {
    initialProps: first,
  });
  return { ...hook, show };
};

describe("useHistoryAsked", () => {
  it("shows them once for the document that is open", () => {
    const { show, rerender, unmount } = watching("open");
    act(() => askHistory("open"));
    expect(show).toHaveBeenCalledExactlyOnceWith("open");

    rerender("other");
    rerender("open");
    unmount();
    const again = watching("open");
    expect(show).toHaveBeenCalledOnce();
    expect(again.show).not.toHaveBeenCalled();
  });

  it("waits until the document asked for opens, and leaves the others alone", () => {
    const { show, rerender } = watching("before");
    act(() => askHistory("later"));
    rerender(undefined);
    rerender("another");
    expect(show).not.toHaveBeenCalled();

    now = 9_999;
    rerender("later");
    expect(show).toHaveBeenCalledExactlyOnceWith("later");
  });

  it("lets go of one that never got to open in ten seconds", () => {
    const { show, rerender } = watching(undefined);
    act(() => askHistory("late"));
    now = 10_000;
    rerender("late");
    now = 0;
    rerender("other");
    rerender("late");
    expect(show).not.toHaveBeenCalled();
  });
});

describe("the earlier versions asked for from outside", () => {
  it("stay up over the document that opens for them", () => {
    const asked = {
      title: "Notes",
      writable: false,
      before: () => Promise.resolve(),
      onWentBack: vi.fn(),
      onError: vi.fn(),
    };
    const { result, rerender } = renderHook((file: string) => useEarlier({ ...asked, file }), {
      initialProps: "first",
    });
    act(() => askHistory("second"));
    expect(result.current.view).toBeFalsy();

    rerender("second");
    expect(result.current.view).toMatchObject({ props: { doc: "second" } });
  });
});
