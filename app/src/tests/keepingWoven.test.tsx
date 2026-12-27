import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useKeeping } from "../ui/useKeeping";

const PLAIN = "Segundo vivo\n";
const AGENT = "Segundo vivo, con lo del agente vivo\n";
const TYPED = "# Deshacer\n\nPrimero vivo\n\nSegundo vivo\n";

// One file on a pretend disk: a save lands only on the print it was typed over, and a weave takes in what changed outside.
const disk = vi.hoisted(() => ({ text: "", n: 0, print: "p0", writes: [] as string[] }));

const stamped = (text: string) => {
  disk.n += 1;
  disk.text = text;
  disk.print = `p${disk.n}`;
  disk.writes.push(text);
};

vi.mock("../core", async (original) => ({
  ...(await original<typeof import("../core")>()),
  noteTrouble: () => Promise.resolve(),
  docOpened: () => Promise.resolve(),
  docWrite: (_id: string, body: string, _anyway?: boolean, since?: string) => {
    if (since !== disk.print) return Promise.reject({ code: "documentMoved" });
    stamped(body);
    return Promise.resolve({ id: "a.md", title: "Deshacer", print: disk.print });
  },
  // Block by block, as the core weaves: a block both sides wrote, each its own way, is a clash.
  docMerge: (_id: string, base: string | undefined, mine: string) => {
    const seen = disk.print;
    const [was, ours, theirs] = [base ?? "", mine, disk.text].map((one) => one.split("\n\n"));
    const blocks = ours.map((one, at) => {
      const before = was[at];
      const other = theirs[at];
      if (one === other || other === before) return one;
      if (one === before) return other;
      return null;
    });
    if (blocks.includes(null)) return Promise.resolve({ torn: 1 });
    stamped(blocks.join("\n\n"));
    return Promise.resolve({ body: disk.text, print: disk.print, seen, title: "Deshacer" });
  },
}));

vi.mock("../drafts", async (original) => ({
  ...(await original<typeof import("../drafts")>()),
  draftSent: () => Promise.resolve(),
  draftLanded: () => {},
  keepDraft: () => {},
}));

const hands = (onWoven = vi.fn()) => ({
  shaped: { current: TYPED },
  typed: { current: 0 },
  lastRead: { current: new Map([["a.md", { text: TYPED, print: "p0" }]]) },
  onScreen: { current: "a.md" as string | null },
  held: { current: null },
  missed: { current: false },
  setClashed: vi.fn(),
  onKept: vi.fn(),
  onError: vi.fn(),
  onSent: vi.fn(),
  onWoven,
});

beforeEach(() => {
  disk.text = TYPED;
  disk.n = 0;
  disk.print = "p0";
  disk.writes = [];
});

describe("an agent's words woven into a save while the page keeps typing", () => {
  it("stay on the disk when a key comes before the page draws them", async () => {
    const given = hands();
    const { result } = renderHook(() => useKeeping(given as never));
    stamped(TYPED.replace(PLAIN, AGENT));
    const first = TYPED.replace("Primero vivo", "Primero vivo uno");

    await act(async () => {
      await result.current.keep("a.md", first);
    });
    expect(given.onWoven).toHaveBeenCalledWith(first, first.replace(PLAIN, AGENT), false);

    // The key lands on the words the page still holds, which never took the agent's in.
    const second = first.replace("Primero vivo uno", "Primero vivo uno dos");
    await act(async () => {
      await result.current.keep("a.md", second);
    });

    expect(disk.text).toBe(second.replace(PLAIN, AGENT));
  });

  it("keep them when the page drew them before the next key", async () => {
    const given = hands();
    const { result } = renderHook(() => useKeeping(given as never));
    stamped(TYPED.replace(PLAIN, AGENT));
    const first = TYPED.replace("Primero vivo", "Primero vivo uno");

    await act(async () => {
      await result.current.keep("a.md", first);
    });
    const drawn = first.replace(PLAIN, AGENT).replace("Primero vivo uno", "Primero vivo uno dos");
    await act(async () => {
      await result.current.keep("a.md", drawn);
    });
    const third = drawn.replace("dos", "dos tres");
    await act(async () => {
      await result.current.keep("a.md", third);
    });

    expect(disk.text).toBe(third);
    expect(given.lastRead.current.get("a.md")).toEqual({ text: third, print: disk.print });
  });

  it("are no clash when the page drew them and the next key writes in the agent's own paragraph", async () => {
    const given = hands();
    const { result } = renderHook(() => useKeeping(given as never));
    stamped(TYPED.replace(PLAIN, AGENT));
    const first = TYPED.replace("Primero vivo", "Primero vivo uno");

    await act(async () => {
      await result.current.keep("a.md", first);
    });
    const edited = first.replace(PLAIN, AGENT).replace("agente vivo", "agente vivo y mio");
    await act(async () => {
      await result.current.keep("a.md", edited);
    });

    expect(disk.text).toBe(edited);
    expect(given.setClashed).not.toHaveBeenCalledWith(expect.objectContaining({ torn: 1 }));
  });

  it("stay when the page was left with a newer save already waiting behind the one that wove them", async () => {
    const given = hands();
    const { result } = renderHook(() => useKeeping(given as never));
    stamped(TYPED.replace(PLAIN, AGENT));
    given.onScreen.current = "b.md";
    const first = TYPED.replace("Primero vivo", "Primero vivo uno");
    const second = first.replace("uno", "uno dos");

    await act(async () => {
      await Promise.all([result.current.keep("a.md", first), result.current.keep("a.md", second)]);
    });

    expect(disk.text).toBe(second.replace(PLAIN, AGENT));
  });

  it("stay when a key comes from the page being left once they are woven", async () => {
    const given = hands();
    const { result } = renderHook(() => useKeeping(given as never));
    stamped(TYPED.replace(PLAIN, AGENT));
    given.onScreen.current = "b.md";
    const first = TYPED.replace("Primero vivo", "Primero vivo uno");
    const second = first.replace("uno", "uno dos");

    for (const words of [first, second]) await act(async () => result.current.keep("a.md", words));

    expect(disk.text).toBe(second.replace(PLAIN, AGENT));
    expect(given.onWoven).not.toHaveBeenCalled();
  });

  it("stay when the very same words are sent twice", async () => {
    const given = hands();
    const { result } = renderHook(() => useKeeping(given as never));
    stamped(TYPED.replace(PLAIN, AGENT));
    given.onScreen.current = "b.md";
    const mine = TYPED.replace("Primero vivo", "Primero vivo uno");

    await act(async () => {
      await Promise.all([result.current.keep("a.md", mine), result.current.keep("a.md", mine)]);
    });

    expect(disk.text).toBe(mine.replace(PLAIN, AGENT));
  });
});

describe("choosing the words of here over a clash", () => {
  it("never sends those of the document that has just taken the screen", async () => {
    const given = hands();
    const { result } = renderHook(() => useKeeping(given as never));
    given.onScreen.current = "b.md";
    given.shaped.current = "# Otro\n";

    await act(async () => {
      await result.current.mineStands("a.md");
    });

    expect(disk.writes).toEqual([]);
  });

  it("sends what waits of another document as its own before holding the next one's", async () => {
    const given = hands();
    const { result } = renderHook(() => useKeeping(given as never));
    const mine = TYPED.replace("Primero vivo", "Primero vivo uno");

    await act(async () => {
      result.current.hold({ id: "a.md", body: mine });
      result.current.hold({ id: "b.md", body: "# Otro\n" });
    });

    expect(disk.text).toBe(mine);
  });
});
