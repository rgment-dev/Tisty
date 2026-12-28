import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cut, holds, leftUnsaved, queued } from "../saving";
import { useKeeping } from "../ui/useKeeping";

const disk = vi.hoisted(() => ({
  writes: [] as string[],
  fails: false,
  held: null as Promise<void> | null,
}));

vi.mock("../core", async (original) => ({
  ...(await original<typeof import("../core")>()),
  noteTrouble: () => Promise.resolve(),
  docWrite: async (id: string, body: string) => {
    if (disk.fails) throw { code: "io" };
    disk.writes.push(body);
    await disk.held;
    return { id, title: "Compras", print: `p${disk.writes.length}` };
  },
}));

vi.mock("../drafts", async (original) => ({
  ...(await original<typeof import("../drafts")>()),
  draftSent: () => Promise.resolve(),
  draftLanded: () => {},
}));

const hands = () => ({
  shaped: { current: "" },
  typed: { current: 0 },
  lastRead: { current: new Map() },
  onScreen: { current: "b.md" as string | null },
  held: { current: null },
  pageRead: { current: 0 },
  missed: { current: false },
  setClashed: vi.fn(),
  onKept: vi.fn(),
  onError: vi.fn(),
  onSent: vi.fn(),
  onWoven: vi.fn(),
});

beforeEach(() => {
  cut("a.md");
  disk.writes = [];
  disk.fails = false;
  disk.held = null;
});

const failedOnce = async () => {
  const { result } = renderHook(() => useKeeping(hands() as never));
  disk.fails = true;
  await act(async () => result.current.keep("a.md", "older"));
  disk.fails = false;
  return result.current;
};

it("never sends again words that failed behind newer ones on their way", async () => {
  const keeping = await failedOnce();
  let lands: () => void = () => undefined;
  disk.held = new Promise((done) => {
    lands = done;
  });

  await act(async () => {
    const newer = keeping.keep("a.md", "newer");
    keeping.again();
    lands();
    await newer;
  });
  await act(async () => new Promise((done) => setTimeout(done, 20)));

  expect(disk.writes).toEqual(["newer"]);
});

it("still sends them again when nothing newer is on its way", async () => {
  const keeping = await failedOnce();
  await act(async () => {
    keeping.again();
    await new Promise((done) => setTimeout(done, 20));
  });
  expect(disk.writes).toEqual(["older"]);
});

it("sends them again as Tisty closes once what else was on its way ends", async () => {
  const keeping = await failedOnce();
  const leaves = holds(() => {}, { resend: keeping.again });
  void queued("a.md", () => new Promise((done) => setTimeout(done, 20)));

  expect(await leftUnsaved()).toBe(false);
  expect(disk.writes).toEqual(["older"]);
  leaves();
});

describe("a retry that comes due", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("never sends older words behind newer ones on their way", async () => {
    const keeping = await failedOnce();
    let lands: () => void = () => undefined;
    disk.held = new Promise((done) => {
      lands = done;
    });
    await act(async () => {
      void keeping.keep("a.md", "newer");
      await vi.advanceTimersByTimeAsync(15_000);
      lands();
      await vi.advanceTimersByTimeAsync(60_000);
    });
    expect(disk.writes).toEqual(["newer"]);
  });

  it("is asked again when what was on its way left the words unsaved", async () => {
    const keeping = await failedOnce();
    expect(keeping).toBeTruthy();
    let over: () => void = () => undefined;
    void queued(
      "a.md",
      () =>
        new Promise<void>((done) => {
          over = done;
        }),
    );
    await act(async () => vi.advanceTimersByTimeAsync(15_000));
    expect(disk.writes).toEqual([]);
    await act(async () => {
      over();
      await vi.advanceTimersByTimeAsync(60_000);
    });
    expect(disk.writes).toEqual(["older"]);
  });
});
