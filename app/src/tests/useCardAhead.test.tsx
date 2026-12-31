import { act, fireEvent, render, renderHook, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AgentDoc } from "../agentDocs";
import {
  SHOWN_WITHIN_MS,
  useCardAhead,
  useKeysBack,
  useOverWords,
  WORDS_WITHIN_MS,
} from "../plugins/calls/interface/useCardAhead";
import { agentAhead, leftBehind } from "../ui/cardAhead";
import type { CardShown } from "../ui/useProposal";

const ipc = vi.hoisted(() => ({
  answer: (_file: string): Promise<unknown> => Promise.resolve(null),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (_cmd: string, args?: { file: string }) => ipc.answer(args?.file ?? ""),
}));

const RULE = "---\nagent: claude/rule/CLAUDE.md\n---\n# Rules\n";
const doc = { kind: "rule", label: "Rules" } as AgentDoc;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
  ipc.answer = () => Promise.resolve(doc);
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

describe("the card read before its document is shown", () => {
  const card = { file: "b.md" };
  const never = () => new Promise<typeof card>(() => {});

  const onItsWay = () => {
    const view = renderHook(({ asked, open }) => useCardAhead<typeof card>(asked, open), {
      initialProps: { asked: "a.md", open: "a.md" },
    });
    view.rerender({ asked: "b.md", open: "a.md" });
    return view;
  };

  const prepare = async (
    view: ReturnType<typeof onItsWay>,
    { read = (): Promise<typeof card | null> => Promise.resolve(card), room = true } = {},
  ) => {
    const done = vi.fn();
    await act(async () => {
      void view.result.current.prepared({ file: "b.md", read, room }).then(done);
      await vi.advanceTimersByTimeAsync(0);
    });
    return done;
  };

  it("waits for the card to be drawn, holding what is shown", async () => {
    const view = onItsWay();
    const done = await prepare(view);
    expect(view.result.current.ahead).toBe(card);
    expect(view.result.current.held).toBe(true);
    expect(done).not.toHaveBeenCalled();

    await act(async () => view.result.current.drawn("b.md"));

    expect(done).toHaveBeenCalled();
  });

  it("is not let go by another card being drawn", async () => {
    const view = onItsWay();
    const done = await prepare(view);

    await act(async () => view.result.current.drawn("a.md"));

    expect(done).not.toHaveBeenCalled();
  });

  it.each([
    ["its card never says it is drawn", () => Promise.resolve(card)],
    ["reading it never ends", never],
  ])("lets go of the screen in time where %s", async (_why, read) => {
    const view = onItsWay();
    const done = await prepare(view, { read });

    await pass(SHOWN_WITHIN_MS - 1);
    expect(done).not.toHaveBeenCalled();
    expect(view.result.current.held).toBe(true);
    await pass(1);

    expect(done).toHaveBeenCalled();
    expect(view.result.current.held).toBe(false);
  });

  it("counts its patience from the click, not from when it starts reading", async () => {
    const view = onItsWay();
    await pass(100);
    const done = await prepare(view, { read: never });

    await pass(SHOWN_WITHIN_MS - 101);
    expect(done).not.toHaveBeenCalled();
    await pass(1);
    expect(done).toHaveBeenCalled();
  });

  it("does not start counting again when the same one is prepared once more", async () => {
    const view = onItsWay();
    await prepare(view, { read: never });
    await pass(100);
    view.rerender({ asked: "b.md", open: "a.md" });
    const again = await prepare(view, { read: never });

    await pass(SHOWN_WITHIN_MS - 100);

    expect(again).toHaveBeenCalled();
    expect(view.result.current.held).toBe(false);
  });

  it("waits for nothing once its patience is already spent", async () => {
    const view = onItsWay();
    await pass(SHOWN_WITHIN_MS);
    const read = vi.fn(never);

    const done = await prepare(view, { read });

    expect(done).toHaveBeenCalled();
    expect(read).not.toHaveBeenCalled();
    expect(view.result.current.held).toBe(false);
  });

  it.each([
    ["it has none", () => Promise.resolve(null)],
    ["reading it fails", () => Promise.reject(new Error("gone"))],
  ])("goes on at once where %s", async (_why, read) => {
    const view = onItsWay();

    const done = await prepare(view, { read });

    expect(done).toHaveBeenCalled();
    expect(view.result.current.ahead).toBeNull();
  });

  it("hands the card over at once where there is no page to draw it on", async () => {
    const view = onItsWay();

    const done = await prepare(view, { room: false });

    expect(done).toHaveBeenCalled();
    expect(view.result.current.ahead).toBe(card);
  });

  it.each(["c.md", "a.md"])("is dropped when %s is asked for instead", async (asked) => {
    const view = onItsWay();
    await prepare(view);
    expect(view.result.current.ahead).not.toBeNull();

    view.rerender({ asked, open: "a.md" });

    expect(view.result.current.ahead).toBeNull();
    expect(view.result.current.held).toBe(false);
  });

  it("never comes back from a read that answers after another was asked for", async () => {
    let answer: (read: typeof card) => void = () => undefined;
    const view = onItsWay();
    await prepare(view, {
      read: () =>
        new Promise((done) => {
          answer = done;
        }),
    });
    view.rerender({ asked: "c.md", open: "a.md" });

    await act(async () => answer(card));

    expect(view.result.current.ahead).toBeNull();
  });

  it("is dropped once its document is the one open", async () => {
    const view = onItsWay();
    await prepare(view);

    view.rerender({ asked: "b.md", open: "b.md" });

    expect(view.result.current.ahead).toBeNull();
    expect(view.result.current.held).toBe(false);
  });
});

describe("what is read ahead of an agent's document", () => {
  const words = () => Promise.resolve(RULE);

  it("is its file, its words and its card together", async () => {
    await expect(agentAhead("b.md", words)).resolves.toEqual({ file: "b.md", body: RULE, doc });
  });

  it("is nothing where the core knows no card for it", async () => {
    ipc.answer = () => Promise.resolve(null);

    await expect(agentAhead("b.md", words)).resolves.toBeNull();
  });

  it("is nothing where its words name no agent", async () => {
    await expect(agentAhead("b.md", () => Promise.resolve("# Notes\n"))).resolves.toBeNull();
  });

  it("does not wait for the core once its words name no agent", async () => {
    ipc.answer = () => new Promise(() => {});

    await expect(agentAhead("b.md", () => Promise.resolve("# Notes\n"))).resolves.toBeNull();
  });
});

describe("what stands over the words while the page still shows the last ones", () => {
  const shownFor = (file: string) => {
    const hands = {
      onEdit: vi.fn(),
      onTaken: vi.fn(() => Promise.resolve()),
      onError: vi.fn(),
      onSettle: vi.fn(() => Promise.resolve()),
    };
    const card: CardShown = {
      card: { doc, file, id: file, editing: false, locked: false, ...hands },
    };
    return { card, hands };
  };

  type Now = { open: string; card: CardShown | null; placed: string; laid?: boolean };

  const standing = (first: Now) => {
    const view = renderHook(
      ({ open, card, placed, laid = true }: Now) => {
        const words = useOverWords(open, leftBehind);
        return { said: words.over({ placed, card }, laid), pageShown: words.pageShown };
      },
      { initialProps: first },
    );
    act(() => view.result.current.pageShown(true));
    return view;
  };

  const [a, b] = [shownFor("a.md"), shownFor("b.md")];
  const atA: Now = { open: "a.md", card: a.card, placed: "over a" };
  const atB: Now = { open: "b.md", card: b.card, placed: "over b" };

  it("stays until the page shows the new words, with the next card waiting unseen", () => {
    const view = standing(atA);

    view.rerender(atB);
    view.rerender(atB);

    expect(view.result.current.said.leaving).toBe(true);
    expect(view.result.current.said.placed).toBe("over a");
    expect(view.result.current.said.card?.card.file).toBe("a.md");
    expect(view.result.current.said.next).toBe(b.card);

    act(() => view.result.current.pageShown(true));

    expect(view.result.current.said).toEqual({
      placed: "over b",
      card: b.card,
      next: null,
      leaving: false,
    });
  });

  it("is not let go by a page made anew that still shows the words before", () => {
    const view = standing(atA);
    view.rerender(atB);

    act(() => view.result.current.pageShown(null));
    act(() => view.result.current.pageShown(false));

    expect(view.result.current.said.leaving).toBe(true);
    expect(view.result.current.said.card?.card.file).toBe("a.md");

    act(() => view.result.current.pageShown(true));

    expect(view.result.current.said.leaving).toBe(false);
    expect(view.result.current.said.card).toBe(b.card);
  });

  it("lays no card over words of a document that had none, though it is known a drawing later", () => {
    const view = standing({ open: "plain.md", card: null, placed: "over plain" });

    view.rerender({ ...atB, card: null });
    view.rerender(atB);

    expect(view.result.current.said.card).toBeNull();
    expect(view.result.current.said.placed).toBe("over plain");
    expect(view.result.current.said.next).toBe(b.card);
  });

  it("forgets the page that went where nothing is on its way", () => {
    const view = standing(atA);

    act(() => view.result.current.pageShown(null));
    view.rerender(atB);

    expect(view.result.current.said.leaving).toBe(false);
  });

  it("neither holds nor remembers what is not laid over the sheet", () => {
    const view = standing(atA);
    view.rerender({ ...atB, laid: false });

    expect(view.result.current.said.leaving).toBe(false);
    expect(view.result.current.said.card).toBe(b.card);

    view.rerender(atB);

    expect(view.result.current.said.leaving).toBe(false);
  });

  it("lets nothing on the card left behind read its document again nor write it", async () => {
    const view = standing(atA);
    view.rerender(atB);
    const left = view.result.current.said.card as CardShown;

    await left.card.onTaken();
    left.card.onEdit(true);

    expect(a.hands.onTaken).not.toHaveBeenCalled();
    expect(a.hands.onEdit).not.toHaveBeenCalled();
  });

  it.each([
    ["with no card", null],
    ["with a card", a.card],
  ])("holds nothing from a document %s to one with none", (_what, card) => {
    const view = standing({ open: "a.md", card, placed: "over a" });

    view.rerender({ open: "b.md", card: null, placed: "over b" });

    expect(view.result.current.said.leaving).toBe(false);
    expect(view.result.current.said.placed).toBe("over b");
  });

  it("lets go where the page never comes", async () => {
    const view = standing(atA);
    view.rerender(atB);

    await pass(WORDS_WITHIN_MS - 1);
    expect(view.result.current.said.leaving).toBe(true);
    await pass(1);

    expect(view.result.current.said.leaving).toBe(false);
    expect(view.result.current.said.card).toBe(b.card);
  });
});

function Held({ held, onLost }: { held: boolean; onLost?: () => void }) {
  const within = useKeysBack(held, onLost);
  return (
    <>
      <main ref={within}>
        <button type="button">inside</button>
        <iframe title="page" />
      </main>
      <input aria-label="outside" />
    </>
  );
}

describe("the keys of what was held", () => {
  const inside = () => screen.getByRole("button", { name: "inside" });
  const outside = () => screen.getByRole("textbox", { name: "outside" });

  const heldWith = (focused: () => HTMLElement) => {
    const view = render(<Held held={false} />);
    focused().focus();
    view.rerender(<Held held />);
    // What an inert element does in a window, which jsdom leaves alone.
    focused().blur();
    return () => view.rerender(<Held held={false} />);
  };

  it("go back to where they were once it is let go", () => {
    const release = heldWith(inside);
    expect(document.activeElement).toBe(document.body);

    release();

    expect(document.activeElement).toBe(inside());
  });

  it("stay where the person took them meanwhile", () => {
    const release = heldWith(inside);
    outside().focus();

    release();

    expect(document.activeElement).toBe(outside());
  });

  it("are not pulled in where they never were", () => {
    const release = heldWith(outside);

    release();

    expect(document.activeElement).toBe(document.body);
  });

  it.each([
    ["once when they were writing on the page", "page", ["a", "b"], 1],
    ["never when none of them writes", "page", ["Shift", "ArrowDown"], 0],
    ["never when they were on a button", "inside", ["a"], 0],
  ])("are told as lost %s", (_, from, keys, times) => {
    const onLost = vi.fn();
    const view = render(<Held held={false} onLost={onLost} />);
    const had = from === "page" ? screen.getByTitle("page") : inside();
    had.focus();
    view.rerender(<Held held onLost={onLost} />);
    had.blur();
    for (const key of keys) fireEvent.keyDown(document.body, { key });
    expect(onLost).not.toHaveBeenCalled();

    // The document that follows may be one only read, and says nothing of the keys of the one before.
    view.rerender(<Held held={false} />);
    fireEvent.keyDown(document.body, { key: "c" });

    expect(onLost).toHaveBeenCalledTimes(times);
  });
});
