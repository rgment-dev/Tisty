import { act, cleanup, render, screen } from "@testing-library/react";
import { useLayoutEffect } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Task } from "../core";
import { erasing } from "../detailing";
import { draftOf, keepDraft, letDraftGo } from "../drafts";
import { asideForgotten, asideWords, setAsideToo } from "../keptAside";
import { t } from "../locales";
import { cut, leftUnsaved } from "../saving";
import { asksSure } from "../sure";
import type { Seat } from "../ui/pageWriter";
import TaskWords from "../ui/TaskWords";
import { laidOver } from "../ui/tableMeanwhile";

const KEY = "task:one";
const FILE = "t_one-0001";

type Sheeted = {
  value: string;
  seat: Seat;
  reading?: boolean;
  onWrite: (text: string) => void;
  onKeep: (text: string, over?: string) => void;
};

const disk = vi.hoisted(() => ({
  file: "",
  body: "",
  held: false,
  unread: false,
  shut: false,
  landed: undefined as number | undefined,
  hand: "",
  // The last turn each window presented, as the core remembers it.
  turns: {} as Record<string, number>,
  took: {} as Record<string, number>,
  unheard: [] as number[],
  sent: 0,
  woven: 0,
  wovenOver: "",
  asked: [] as { n: number; body: string }[],
  erased: [] as string[],
  opening: null as Promise<void> | null,
  saving: null as Promise<void> | null,
  answering: null as Promise<void> | null,
  weaving: null as Promise<void> | null,
  woveUnheard: null as Promise<void> | null,
  stepsRefused: "",
  sheets: [] as Sheeted[],
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (
    cmd: string,
    args: Record<string, string> & { turn: { hand: string; n: number }; unheard?: number[] },
  ) => {
    const { hand = "", n = 0 } = args.turn ?? {};
    const late = () => n < (disk.turns[hand] ?? 0);
    if (cmd === "task_doc_open") {
      disk.hand = args.turn.hand;
      const read = { file: disk.file, body: disk.body, held: disk.held, print: disk.body };
      await disk.opening;
      if (disk.unread) {
        disk.unread = false;
        throw { code: "storeBusy" };
      }
      return read;
    }
    if (cmd === "task_step_dates") return [];
    if (cmd === "task_doc_make") {
      disk.file = FILE;
      disk.body = args.body;
      return { file: FILE, print: disk.body };
    }
    if (cmd === "doc_write") {
      disk.asked.push({ n: args.turn.n, body: args.body });
      await disk.saving;
      if (disk.shut) throw { code: "documentHeldOpen" };
      if (disk.hand !== hand || late()) throw { code: "saveLate", name: FILE };
      disk.turns[hand] = n;
      disk.sent += 1;
      if (args.body !== disk.body && args.since !== undefined && args.since !== disk.body)
        throw { code: "documentMoved", name: FILE, landed: disk.landed ?? disk.took[hand] };
      disk.body = args.body;
      disk.took[hand] = n;
      const print = disk.body;
      await disk.answering;
      return { id: FILE, title: "", print };
    }
    if (cmd === "task_doc_merge") {
      disk.woven += 1;
      if (disk.shut) throw { code: "documentHeldOpen" };
      await disk.weaving;
      if (late()) throw { code: "saveLate", name: FILE };
      disk.turns[hand] = n;
      disk.hand = hand;
      disk.unheard = args.unheard ?? [];
      const landed = disk.took[hand];
      if (disk.unheard.includes(landed)) throw { code: "documentMoved", name: FILE, landed };
      disk.wovenOver = args.base;
      const mine = args.prefer === "mine" ? args.mine : null;
      const woven = laidOver(args.base, args.mine, disk.body) ?? mine;
      if (woven === null) return false;
      disk.body = woven;
      disk.took[hand] = n;
      await disk.woveUnheard;
      if (disk.stepsRefused) throw { code: disk.stepsRefused, landed: n };
      return true;
    }
    if (cmd === "erase") return disk.erased;
    return null;
  },
}));

vi.mock("../ui/Sheet", () => ({
  default: (props: Sheeted) => {
    disk.sheets.push(props);
    const { seat, value, reading, onWrite } = props;
    useLayoutEffect(() => {
      seat.current = (next) => {
        const words = reading ? null : next(value);
        if (words === null) return false;
        onWrite(words);
        return true;
      };
      return () => {
        seat.current = null;
      };
    });
    return <p data-testid="sheet">{value}</p>;
  },
}));

const task = { id: "one", title: "Compras", status: "open" } as unknown as Task;
const DONE = { ...task, status: "done" } as Task;
const STEPPED = { ...task, volume: { steps: 1, steps_done: 1 } } as Task;
const told: unknown[] = [];

const opened = async () => {
  const view = render(<TaskWords task={task} onError={(e) => told.push(e)} />);
  await screen.findByTestId("sheet");
  return view;
};
const last = () => disk.sheets[disk.sheets.length - 1];
const typed = (words: string) => act(async () => last().onWrite(words));
const rests = () =>
  act(async () => {
    window.dispatchEvent(new Event("blur"));
    await new Promise((done) => setTimeout(done, 20));
  });

const WAS = "# Compras\n\nleche\n\nx^2\n";
const LATE = "# Compras\n\nleche\n\nx^3\n";
const NEWER = "# Compras\n\nleche y pan\n\nx^2\n";
const BOTH = "# Compras\n\nleche y pan\n\nx^3\n";

beforeEach(() => {
  Object.assign(disk, {
    file: FILE,
    body: WAS,
    held: false,
    unread: false,
    shut: false,
    landed: undefined,
    sent: 0,
    woven: 0,
    opening: null,
    saving: null,
    answering: null,
    weaving: null,
    woveUnheard: null,
    stepsRefused: "",
    turns: {},
    took: {},
    unheard: [],
    asked: [],
  });
  disk.sheets = [];
  told.length = 0;
});

afterEach(() => {
  vi.useRealTimers();
  cleanup();
  cut(KEY);
  letDraftGo(KEY);
  asideForgotten(KEY);
});

it("are saved at once when nobody has opened the page since", async () => {
  const view = await opened();
  const { onKeep } = last();
  view.unmount();
  onKeep(LATE, WAS);
  await rests();
  expect(disk.body).toBe(LATE);
});

it("go over the last words of the page they come from, which left after them", async () => {
  const view = await opened();
  const { onKeep } = last();
  view.unmount();
  onKeep(NEWER, WAS);
  onKeep(LATE, WAS);
  await rests();
  expect(disk.body).toBe(BOTH);
});

it("are kept aside when the last words of their own page left no place for them", async () => {
  const view = await opened();
  const { onKeep } = last();
  const now = WAS.replace("x^2", "y^9");
  view.unmount();
  onKeep(now, WAS);
  onKeep(LATE, WAS);
  await rests();
  expect(disk.body).toBe(now);
  expect(asideWords(`${KEY}\n`)).toBe(LATE);
  expect(told).toHaveLength(1);
});

it("go over what was written on the page once it was opened again", async () => {
  Object.assign(disk, { file: "", body: WAS });
  const view = await opened();
  const { onKeep } = last();
  await typed(`${WAS}\nuna\n`);
  await rests();
  view.unmount();
  await opened();
  await typed(`${NEWER}\nuna\n`);
  await rests();
  await act(async () => onKeep(`${LATE}\nuna\n`, `${WAS}\nuna\n`));
  await rests();
  expect(disk.body).toBe(`${BOTH}\nuna\n`);
  expect(last().value).toBe(`${BOTH}\nuna\n`);
  await typed(`${BOTH}\nuna y dos\n`);
  await rests();
  expect(disk.body).toBe(`${BOTH}\nuna y dos\n`);
});

it("are kept aside and told once when the page was opened since, written on and closed again", async () => {
  const first = await opened();
  const { onKeep } = last();
  first.unmount();
  const second = await opened();
  await typed(NEWER);
  second.unmount();
  await rests();
  onKeep(LATE, WAS);
  expect(asideWords(`${KEY}\n`)).toBe(LATE);
  await rests();
  expect(disk.body).toBe(NEWER);
  expect(told).toHaveLength(1);
});

const readLater = () => {
  let read: () => void = () => undefined;
  disk.opening = new Promise((done) => {
    read = done;
  });
  return () => act(async () => read());
};

it("are saved while the page is still being read, and shown by it, which would not say them", async () => {
  const view = await opened();
  const { onKeep } = last();
  view.unmount();
  const read = readLater();
  render(<TaskWords task={task} onError={(e) => told.push(e)} />);
  await rests();
  onKeep(LATE, WAS);
  await rests();
  await read();
  expect((await screen.findByTestId("sheet")).textContent).toBe(LATE);
  expect(disk.body).toBe(LATE);
  expect(asideWords(`${KEY}\n`)).toBeUndefined();
  expect(told).toEqual([]);
});

it("are saved when the page opened since was left before it was shown", async () => {
  const first = await opened();
  const { onKeep } = last();
  first.unmount();
  readLater();
  const second = render(<TaskWords task={task} onError={(e) => told.push(e)} />);
  await rests();
  second.unmount();
  onKeep(LATE, WAS);
  await rests();
  expect(disk.body).toBe(LATE);
  expect(asideWords(`${KEY}\n`)).toBeUndefined();
});

it("are saved when their page could not be read again before it closed", async () => {
  const view = await opened();
  const { onKeep } = last();
  disk.unread = true;
  view.rerender(<TaskWords task={DONE} onError={(e) => told.push(e)} />);
  await rests();
  expect(told).toHaveLength(1);
  view.unmount();
  onKeep(LATE, WAS);
  await rests();
  expect(disk.body).toBe(LATE);
  expect(asideWords(`${KEY}\n`)).toBeUndefined();
});

it.each([
  ["at once", false],
  ["once the closed task is open again", true],
])("are kept aside and told once when a task done takes no more, refused %s", async (_, late) => {
  const view = await opened();
  let refuse: () => void = () => undefined;
  const refused = new Promise<void>((_, no) => {
    refuse = () => no({ code: "documentAway" });
  });
  refused.catch(() => {});
  if (!late) refuse();
  disk.saving = refused;
  await typed(NEWER);
  view.unmount();
  if (!late) await rests();
  told.length = 0;
  disk.held = true;
  render(<TaskWords task={DONE} onError={(e) => told.push(e)} />);
  await rests();
  await act(async () => refuse());
  await screen.findByTestId("sheet");
  expect(asideWords(`${KEY}\n`)).toBe(NEWER);
  expect(draftOf(KEY)).toBeUndefined();
  expect(told.filter((one) => one === t("inPlaceAside"))).toHaveLength(1);
});

it.each(["documentHeldOpen", "documentMoved"])(
  "are kept aside when their save is refused as %s with a newer page already shown",
  async (code) => {
    const first = await opened();
    let refuse: () => void = () => undefined;
    const refused = new Promise<void>((_, no) => {
      refuse = () => no({ code, name: FILE });
    });
    refused.catch(() => {});
    disk.saving = refused;
    await typed(LATE);
    first.unmount();
    render(<TaskWords task={task} onError={(e) => told.push(e)} />);
    await screen.findByTestId("sheet", {}, { timeout: 4500 });
    await act(async () => refuse());
    await rests();
    expect(asideWords(`${KEY}\n`)).toBe(LATE);
    expect(draftOf(KEY)).toBeUndefined();
    disk.saving = null;
    await typed(NEWER);
    await rests();
    expect(disk.body).toBe(NEWER);
    expect(asideWords(`${KEY}\n`)).toBe(LATE);
    expect(told).toEqual([t("inPlaceAside")]);
    expect(await leftUnsaved()).toBe(false);
  },
  8000,
);

it("lets a draft go in silence when the closed page already says it", async () => {
  keepDraft(KEY, { words: WAS, base: WAS });
  render(<TaskWords task={DONE} onError={(e) => told.push(e)} />);
  await screen.findByTestId("sheet");
  expect(draftOf(KEY)).toBeUndefined();
  expect(asideWords(`${KEY}\n`)).toBeUndefined();
  expect(told).toEqual([]);
});

it("leave nothing on this computer once their task is deleted", async () => {
  setAsideToo(KEY, LATE);
  keepDraft("task:copy", { words: LATE, base: WAS });
  setAsideToo("task:copy", LATE);
  keepDraft("task:apart", { words: LATE, base: WAS });
  disk.erased = ["one", "copy"];
  asksSure(() => Promise.resolve(true));
  await new Promise<void>((gone, fail) => erasing(task, { clear: () => {}, gone, fail }));
  asksSure(null);
  for (const key of [KEY, "task:copy"]) {
    expect(draftOf(key)).toBeUndefined();
    expect(asideWords(`${key}\n`)).toBeUndefined();
  }
  expect(draftOf("task:apart")?.words).toBe(LATE);
  letDraftGo("task:apart");
});

it("are kept aside when the page is read again under them, for the one shown goes", async () => {
  const view = await opened();
  const { onKeep } = last();
  view.unmount();
  const again = await opened();
  let read: () => void = () => undefined;
  disk.opening = new Promise((done) => {
    read = done;
  });
  again.rerender(<TaskWords task={DONE} onError={(e) => told.push(e)} />);
  onKeep(LATE, WAS);
  await act(async () => read());
  await rests();
  expect(asideWords(`${KEY}\n`)).toBe(LATE);
  expect(told).toHaveLength(1);
});

it("never take away those another opening answered before them", async () => {
  Object.assign(disk, { file: "" });
  const first = await opened();
  const early = last().onKeep;
  await typed(`${WAS}\nuna\n`);
  await rests();
  first.unmount();
  const second = await opened();
  const { onKeep } = last();
  second.unmount();
  early(`${LATE}\nuna\n`, `${WAS}\nuna\n`);
  onKeep(`${NEWER}\nuna\n`, `${WAS}\nuna\n`);
  await rests();
  expect(disk.body).toBe(`${NEWER}\nuna\n`);
  expect(asideWords(`${KEY}\n`)).toBe(`${LATE}\nuna\n`);
});

it("are read by a page opened while they are being saved", async () => {
  const first = await opened();
  const { onKeep } = last();
  let save: () => void = () => undefined;
  disk.saving = new Promise((done) => {
    save = done;
  });
  first.unmount();
  onKeep(LATE, WAS);
  render(<TaskWords task={task} onError={(e) => told.push(e)} />);
  await rests();
  expect(screen.queryByTestId("sheet")).toBeNull();
  await act(async () => save());
  expect((await screen.findByTestId("sheet")).textContent).toBe(LATE);
});

it("keep no page from opening when their save hangs", async () => {
  const first = await opened();
  const { onKeep } = last();
  let save: () => void = () => undefined;
  disk.saving = new Promise((done) => {
    save = done;
  });
  first.unmount();
  onKeep(LATE, WAS);
  render(<TaskWords task={task} onError={(e) => told.push(e)} />);
  await screen.findByTestId("sheet", {}, { timeout: 4500 });
  await act(async () => save());
}, 8000);

it.each([
  ["the page says something else there by now", false],
  ["the page only reads", true],
])("are kept aside and told once when %s", async (_, held) => {
  const first = await opened();
  const { onKeep } = last();
  first.unmount();
  disk.held = held;
  await opened();
  const now = held ? WAS : WAS.replace("x^2", "y^9");
  if (!held) await typed(now);
  await rests();
  await act(async () => onKeep(LATE, WAS));
  await rests();
  expect(disk.body).toBe(now);
  expect(asideWords(`${KEY}\n`)).toBe(LATE);
  expect(told).toHaveLength(1);
});

const savesLater = () => {
  let save: () => void = () => undefined;
  disk.saving = new Promise((done) => {
    save = done;
  });
  return () =>
    act(async () => {
      disk.saving = null;
      save();
    });
};
const clash = () => screen.queryByText(t("clashSave"));

it("that land once a page with the older ones is shown stay under what is typed on it", async () => {
  const first = await opened();
  const { onKeep } = last();
  const save = savesLater();
  first.unmount();
  onKeep(LATE, WAS);
  render(<TaskWords task={task} onError={(e) => told.push(e)} />);
  await screen.findByTestId("sheet", {}, { timeout: 4500 });
  expect(last().value).toBe(WAS);
  await save();
  await typed(NEWER);
  await rests();
  expect(disk.body).toBe(BOTH);
  expect(last().value).toBe(BOTH);
  expect(clash()).toBeNull();
}, 8000);

it("given up on after a while, that land under a page opened since, stay there too", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"], shouldAdvanceTime: true });
  const first = await opened();
  const { onKeep } = last();
  const save = savesLater();
  first.unmount();
  onKeep(LATE, WAS);
  render(<TaskWords task={task} onError={(e) => told.push(e)} />);
  await act(() => vi.advanceTimersByTimeAsync(4000));
  await screen.findByTestId("sheet");
  await act(() => vi.advanceTimersByTimeAsync(30_000));
  await save();
  await typed(NEWER);
  await rests();
  expect(disk.wovenOver).toBe(WAS);
  expect(disk.body).toBe(BOTH);
  expect(clash()).toBeNull();
}, 8000);

it("given up on after a while are what the next ones go over once they are there, answered or not", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"], shouldAdvanceTime: true });
  await opened();
  let answer: () => void = () => undefined;
  disk.answering = new Promise((done) => {
    answer = done;
  });
  await typed(LATE);
  await rests();
  expect(disk.body).toBe(LATE);
  await act(() => vi.advanceTimersByTimeAsync(30_000));
  disk.answering = null;
  const now = LATE.replace("x^3", "x^3 + 1");
  await typed(now);
  await rests();
  expect(disk.wovenOver).toBe(LATE);
  expect(disk.body).toBe(now);
  await act(async () => answer());
  await typed(`${now}\nsal\n`);
  await rests();
  expect(disk.body).toBe(`${now}\nsal\n`);
  expect(clash()).toBeNull();
}, 8000);

it("typed while their page is read again are never written over by the next key", async () => {
  const view = await opened();
  const read = readLater();
  view.rerender(<TaskWords task={DONE} onError={(e) => told.push(e)} />);
  view.rerender(<TaskWords task={task} onError={(e) => told.push(e)} />);
  await typed(LATE);
  await read();
  await rests();
  expect(disk.body).toBe(LATE);
  await typed(NEWER);
  await rests();
  expect(disk.body).toBe(BOTH);
  expect(clash()).toBeNull();
});

it("typed without a pause over slow saves are each saved over the last, with nothing to weave", async () => {
  await opened();
  let words = WAS;
  for (let one = 0; one < 12; one += 1) {
    const save = savesLater();
    words = `${words}\n${one}\n`;
    await typed(words);
    await act(async () => void window.dispatchEvent(new Event("blur")));
    words = `${words}y\n`;
    await typed(words);
    await act(async () => void window.dispatchEvent(new Event("blur")));
    await save();
  }
  await rests();
  expect(disk.body).toBe(words);
  expect(disk.sent).toBeGreaterThan(12);
  expect(disk.woven).toBe(0);
  expect(clash()).toBeNull();
});

it("typed over a page someone else wrote on meanwhile are woven into it", async () => {
  await opened();
  disk.body = LATE;
  await typed(NEWER);
  await rests();
  expect(disk.body).toBe(BOTH);
  expect(last().value).toBe(BOTH);
  await typed(`${BOTH}\nsal\n`);
  await rests();
  expect(disk.body).toBe(`${BOTH}\nsal\n`);
  expect(disk.woven).toBe(1);
  expect(clash()).toBeNull();
});

it("are saved all the same once another window has taken the page, which is taken back", async () => {
  await opened();
  disk.hand = "another";
  disk.body = LATE;
  await typed(NEWER);
  await rests();
  expect(disk.body).toBe(BOTH);
  await typed(`${BOTH}\nsal\n`);
  await rests();
  expect(disk.body).toBe(`${BOTH}\nsal\n`);
  expect(disk.woven).toBe(1);
  expect(told).toEqual([]);
});

it.each([
  ["nobody wrote on it", WAS, NEWER],
  ["someone else wrote on it", LATE, BOTH],
])(
  "left by a page whose file was shut are saved once it opens, with no clash, when %s",
  async (_, body, end) => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"], shouldAdvanceTime: true });
    keepDraft(KEY, { words: NEWER, base: WAS });
    Object.assign(disk, { body, shut: true });
    await opened();
    await rests();
    expect(last().value).toBe(NEWER);
    expect(clash()).toBeNull();
    disk.shut = false;
    await act(() => vi.advanceTimersByTimeAsync(20_000));
    expect(disk.body).toBe(end);
    expect(last().value).toBe(end);
    expect(clash()).toBeNull();
    expect(draftOf(KEY)).toBeUndefined();
  },
  8000,
);

it("given up on that land once their page is gone leave no draft to bring them back", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"], shouldAdvanceTime: true });
  const view = await opened();
  const save = savesLater();
  await typed(LATE);
  view.unmount();
  await act(() => vi.advanceTimersByTimeAsync(31_000));
  expect(draftOf(KEY)?.words).toBe(LATE);
  await save();
  await rests();
  expect(disk.body).toBe(LATE);
  expect(draftOf(KEY)).toBeUndefined();
}, 8000);

it("typed while a page woven is read again, which fails, are kept", async () => {
  await opened();
  disk.body = LATE;
  const read = readLater();
  await typed(NEWER);
  await rests();
  disk.unread = true;
  const more = `${NEWER}\nsal\n`;
  await typed(more);
  await read();
  await rests();
  expect(disk.unread).toBe(false);
  expect(disk.body).toBe(`${BOTH}\nsal\n`);
  expect((await screen.findByTestId("sheet")).textContent).toBe(`${BOTH}\nsal\n`);
});

it("undone while a slow save is out never write over what someone else wrote meanwhile", async () => {
  const view = await opened();
  const theirs = `${WAS}\nsal\n`;
  disk.body = theirs;
  const read = readLater();
  view.rerender(<TaskWords task={STEPPED} onError={(e) => told.push(e)} />);
  await rests();
  const save = savesLater();
  for (const words of [NEWER, WAS]) {
    await typed(words);
    await act(async () => void window.dispatchEvent(new Event("blur")));
  }
  await read();
  await save();
  await rests();
  expect(disk.body).toBe(theirs);
  expect(last().value).toBe(theirs);
  expect(clash()).toBeNull();
});

it("that landed while the page was read for a step are not taken off the screen", async () => {
  const view = await opened();
  const read = readLater();
  view.rerender(<TaskWords task={STEPPED} onError={(e) => told.push(e)} />);
  await rests();
  await typed(NEWER);
  await rests();
  expect(disk.body).toBe(NEWER);
  await read();
  await rests();
  expect(last().value).toBe(NEWER);
  expect(disk.body).toBe(NEWER);
  expect(clash()).toBeNull();
});

const givesUp = () => act(() => vi.advanceTimersByTimeAsync(31_000));
const slowly = () =>
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"], shouldAdvanceTime: true });

it("given up on with their page closed, that land under the next one before it is shown, stay there", async () => {
  slowly();
  const first = await opened();
  const save = savesLater();
  await typed(LATE);
  first.unmount();
  await givesUp();
  const read = readLater();
  render(<TaskWords task={task} onError={(e) => told.push(e)} />);
  await rests();
  await save();
  await read();
  await screen.findByTestId("sheet");
  await typed(NEWER);
  await rests();
  expect(disk.body).toBe(BOTH);
  expect(last().value).toBe(BOTH);
  expect(clash()).toBeNull();
}, 8000);

it("given up on three times are what the next ones go over, though only the second landed", async () => {
  slowly();
  await opened();
  disk.saving = new Promise(() => {});
  const words = [1, 2, 3].map((one) => `${WAS}\nsal ${one}\n`);
  for (const one of words) {
    await typed(one);
    await rests();
    await givesUp();
  }
  const second = disk.asked.find((one) => one.body === words[1]);
  Object.assign(disk, { body: words[1], landed: second?.n, saving: null });
  await typed(`${WAS}\nsal 4\n`);
  await rests();
  await act(() => vi.advanceTimersByTimeAsync(31_000));
  expect(disk.wovenOver).toBe(words[1]);
  expect(disk.body).toBe(`${WAS}\nsal 4\n`);
}, 8000);

it("that wait on a weave with no answer are saved once it is given up on", async () => {
  slowly();
  await opened();
  disk.body = LATE;
  disk.weaving = new Promise(() => {});
  await typed(NEWER);
  await rests();
  disk.weaving = null;
  await givesUp();
  await act(() => vi.advanceTimersByTimeAsync(20_000));
  expect(disk.body).toBe(BOTH);
  expect(last().value).toBe(BOTH);
  expect(clash()).toBeNull();
}, 8000);

it("are said to wait again when the file is held once more after a weave", async () => {
  slowly();
  await opened();
  Object.assign(disk, { body: LATE, shut: true });
  await typed(NEWER);
  await rests();
  expect(told).toHaveLength(1);
  disk.shut = false;
  await act(() => vi.advanceTimersByTimeAsync(20_000));
  expect(disk.body).toBe(BOTH);
  disk.shut = true;
  await typed(`${BOTH}\nsal\n`);
  await rests();
  expect(told).toHaveLength(2);
}, 8000);

it("are saved with no clash once another window has only read the page", async () => {
  await opened();
  disk.hand = "another";
  await typed(NEWER);
  await rests();
  expect(disk.body).toBe(NEWER);
  expect(last().value).toBe(NEWER);
  expect(clash()).toBeNull();
  expect(told).toEqual([]);
});

it("typed after standing by one's own, on a page that could not be read again, are saved", async () => {
  await opened();
  disk.body = WAS.replace("x^2", "y^9");
  await typed(LATE);
  await rests();
  expect(clash()).not.toBeNull();
  disk.unread = true;
  await act(async () => clash()?.click());
  await rests();
  expect(disk.unread).toBe(false);
  expect(disk.body).toBe(LATE);
  await typed(BOTH);
  await rests();
  expect(disk.body).toBe(BOTH);
});

it("typed while one's own words are being stood by are saved after them", async () => {
  await opened();
  disk.body = WAS.replace("x^2", "y^9");
  await typed(LATE);
  await rests();
  let weave: () => void = () => undefined;
  disk.weaving = new Promise((done) => {
    weave = done;
  });
  await act(async () => clash()?.click());
  await typed(BOTH);
  disk.weaving = null;
  await act(async () => weave());
  await rests();
  expect(disk.body).toBe(BOTH);
  expect(last().value).toBe(BOTH);
});

const plus = (words: string) => words.replace("leche", "una\n\nleche");
const FOO = plus(BOTH);
const stalled = () => {
  disk.woveUnheard = new Promise(() => {});
};
const answersAgain = () => {
  disk.woveUnheard = null;
};
const retried = () => act(() => vi.advanceTimersByTimeAsync(20_000));

it("undone while a weave that landed goes unanswered do not come back", async () => {
  slowly();
  await opened();
  disk.body = LATE;
  stalled();
  await typed(plus(NEWER));
  await rests();
  expect(disk.body).toBe(FOO);
  answersAgain();
  await typed(NEWER);
  await givesUp();
  await retried();
  expect(disk.body).toBe(BOTH);
  expect(last().value).toBe(BOTH);
  expect(clash()).toBeNull();
}, 8000);

it("rewritten while a weave that landed goes unanswered clash with nobody and are said once", async () => {
  slowly();
  await opened();
  disk.body = LATE;
  stalled();
  await typed(NEWER);
  await rests();
  answersAgain();
  await typed(NEWER.replace("leche y pan", "leche y pan de molde"));
  await givesUp();
  await retried();
  expect(disk.body).toBe(BOTH.replace("leche y pan", "leche y pan de molde"));
  expect(clash()).toBeNull();
}, 8000);

it("of a weave given up on land nowhere once newer ones are saved", async () => {
  slowly();
  await opened();
  disk.body = LATE;
  let weave: () => void = () => undefined;
  disk.weaving = new Promise((done) => {
    weave = done;
  });
  await typed(plus(NEWER));
  await rests();
  disk.weaving = null;
  await typed(NEWER);
  await givesUp();
  await retried();
  expect(disk.body).toBe(BOTH);
  await act(async () => weave());
  await rests();
  expect(disk.body).toBe(BOTH);
  expect(clash()).toBeNull();
}, 8000);

it("left by a page whose last weave landed unanswered are woven over it by the one opened next", async () => {
  slowly();
  const view = await opened();
  disk.body = LATE;
  stalled();
  await typed(plus(NEWER));
  await rests();
  await typed(NEWER);
  view.unmount();
  answersAgain();
  await givesUp();
  expect(disk.body).toBe(FOO);
  await opened();
  await rests();
  expect(disk.body).toBe(BOTH);
  expect(last().value).toBe(BOTH);
  expect(clash()).toBeNull();
}, 8000);

const clashes = async () => {
  await opened();
  disk.body = WAS.replace("x^2", "y^9");
  await typed(LATE);
  await rests();
  expect(clash()).not.toBeNull();
};

it("stood by that landed unanswered are not asked about again, nor bring back what was undone", async () => {
  slowly();
  await clashes();
  await typed(plus(LATE));
  stalled();
  await act(async () => clash()?.click());
  expect(disk.body).toBe(plus(LATE));
  answersAgain();
  await typed(LATE);
  await givesUp();
  await retried();
  expect(disk.body).toBe(LATE);
  expect(last().value).toBe(LATE);
  expect(clash()).toBeNull();
}, 8000);

it("stood by that never got there are asked about again, and written nowhere meanwhile", async () => {
  slowly();
  await clashes();
  let weave: () => void = () => undefined;
  disk.weaving = new Promise((done) => {
    weave = done;
  });
  await act(async () => clash()?.click());
  disk.weaving = null;
  await givesUp();
  await retried();
  expect(clash()).not.toBeNull();
  await act(async () => weave());
  await rests();
  expect(disk.body).toBe(WAS.replace("x^2", "y^9"));
  expect(draftOf(KEY)?.words).toBe(LATE);
}, 8000);

it("tried again and again over a held file are not kept once each is refused", async () => {
  slowly();
  await opened();
  disk.shut = true;
  for (let one = 0; one < 6; one += 1) {
    await typed(NEWER.replace("pan", `pan ${one}`));
    await rests();
  }
  Object.assign(disk, { shut: false, body: LATE });
  await retried();
  expect(disk.woven).toBe(1);
  expect(disk.unheard).toEqual([]);
  expect(disk.body).toBe(BOTH.replace("pan", "pan 5"));
}, 8000);

it("typed after a try that failed are what the page opened next goes on from, never its older draft", async () => {
  slowly();
  const view = await opened();
  disk.shut = true;
  await typed(NEWER);
  await rests();
  expect(draftOf(KEY)?.words).toBe(NEWER);
  const newest = NEWER.replace("pan", "pan y sal");
  const save = savesLater();
  disk.shut = false;
  await typed(newest);
  view.unmount();
  render(<TaskWords task={task} onError={(e) => told.push(e)} />);
  await rests();
  await act(() => vi.advanceTimersByTimeAsync(4000));
  await screen.findByTestId("sheet");
  await save();
  await rests();
  expect(disk.body).toBe(newest);
  expect(last().value).toBe(newest);
  expect(clash()).toBeNull();
}, 8000);

it.each(["storeBusy", "internalNamed"])(
  "woven whose steps were refused as %s are there, neither asked about nor brought back",
  async (code) => {
    slowly();
    const settles = vi.fn(async (_before: string, _now: string) => null);
    const view = render(<TaskWords task={task} onSettle={settles} />);
    await screen.findByTestId("sheet");
    Object.assign(disk, { body: LATE, stepsRefused: code });
    await typed(plus(NEWER));
    await rests();
    expect(disk.body).toBe(FOO);
    expect(last().value).toBe(FOO);
    expect(clash()).toBeNull();
    disk.stepsRefused = "";
    await typed(BOTH);
    await rests();
    await retried();
    expect(disk.body).toBe(BOTH);
    view.unmount();
    await rests();
    expect(settles.mock.calls[0]?.slice(0, 2)).toEqual([WAS, BOTH]);
  },
  8000,
);

// Each window has its own copy of every module, as in the app: its own hand, its own lines and its own drafts.
const inWindow = async () => {
  vi.resetModules();
  const lib = await import("@testing-library/react");
  const { default: Words } = await import("../ui/TaskWords");
  const { container } = lib.render(<Words task={task} />);
  await lib.waitFor(() => expect(container.querySelector("[data-testid=sheet]")).not.toBeNull());
  const { seat } = last();
  const now = () => disk.sheets.filter((one) => one.seat === seat).slice(-1)[0];
  return {
    says: () => container.querySelector("[data-testid=sheet]")?.textContent ?? "",
    asks: () => container.querySelector("button")?.textContent === t("clashSave"),
    types: (from: string, to: string) =>
      lib.act(async () => now().onWrite(now().value.replace(from, to))),
    rests: () => lib.act(() => new Promise<void>((done) => setTimeout(done, 20))),
    leaves: () => lib.cleanup(),
  };
};
const bothRest = async (windows: readonly { rests: () => Promise<void> }[]) => {
  window.dispatchEvent(new Event("blur"));
  for (let one = 0; one < 4; one += 1) for (const each of windows) await each.rests();
};

it("typed over a save that landed unanswered are saved as they were left once Tisty starts again", async () => {
  slowly();
  const view = await opened();
  disk.answering = new Promise(() => {});
  await typed(plus(WAS));
  await rests();
  expect(disk.body).toBe(plus(WAS));
  await typed(NEWER);
  disk.shut = true;
  await givesUp();
  view.unmount();
  await givesUp();
  expect(disk.body).toBe(plus(WAS));
  Object.assign(disk, { answering: null, shut: false });
  vi.useRealTimers();
  const again = await inWindow();
  await bothRest([again]);
  expect(disk.body).toBe(NEWER);
  expect(again.says()).toBe(NEWER);
  expect(again.asks()).toBe(false);
  again.leaves();
}, 8000);

it("typed while a weave is sent again over what landed stay in the draft, never the ones before", async () => {
  slowly();
  const view = await opened();
  disk.body = LATE;
  stalled();
  await typed(plus(NEWER));
  await rests();
  view.unmount();
  answersAgain();
  await givesUp();
  const held = [0, 1].map(() => {
    let go: () => void = () => undefined;
    const waits = new Promise<void>((done) => {
      go = done;
    });
    return { waits, go };
  });
  disk.weaving = held[0].waits;
  await opened();
  await typed(NEWER);
  await rests();
  expect(draftOf(KEY)?.words).toBe(NEWER);
  disk.weaving = held[1].waits;
  await act(async () => held[0].go());
  await rests();
  expect(disk.woven).toBe(3);
  expect(draftOf(KEY)?.words).toBe(NEWER);
  disk.weaving = null;
  await act(async () => held[1].go());
  await rests();
  expect(disk.body).toBe(BOTH);
}, 8000);

it("typed in two windows at the same time are all kept, wherever each wrote", async () => {
  disk.body = "# Compras\n\nuna:\n\nmedio\n\notra:\n";
  const [one, other] = [await inWindow(), await inWindow()];
  const said = (many: number) => Array.from({ length: many }, (_, n) => ` ${n}`).join("");
  for (let round = 0; round < 8; round += 1) {
    await one.types(`una:${said(round)}`, `una:${said(round + 1)}`);
    await other.types(`otra:${said(round)}`, `otra:${said(round + 1)}`);
    if (round % 3 !== 1) await bothRest([one, other]);
  }
  await bothRest([one, other]);
  await one.types("medio", "medio!");
  await bothRest([one, other]);
  expect(disk.body).toBe(`# Compras\n\nuna:${said(8)}\n\nmedio!\n\notra:${said(8)}\n`);
  expect(one.says()).toBe(disk.body);
  expect([one.asks(), other.asks()]).toEqual([false, false]);
  one.leaves();
  other.leaves();
});

it("typed over the same words in two windows at the same time are asked about, never written over", async () => {
  const [one, other] = [await inWindow(), await inWindow()];
  await one.types("leche", "huevos");
  await other.types("leche", "harina");
  await bothRest([one, other]);
  expect([one.asks(), other.asks()].filter(Boolean)).toHaveLength(1);
  const [kept, asked] = one.asks() ? [other, one] : [one, other];
  expect(disk.body).toBe(kept.says());
  expect(asked.says()).not.toBe(kept.says());
  one.leaves();
  other.leaves();
});
