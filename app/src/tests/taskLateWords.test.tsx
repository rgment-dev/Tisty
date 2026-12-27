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
  opening: null as Promise<void> | null,
  saving: null as Promise<void> | null,
  sheets: [] as Sheeted[],
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string, args: Record<string, string>) => {
    if (cmd === "task_doc_open") {
      const read = { file: disk.file, body: disk.body, held: disk.held };
      await disk.opening;
      if (disk.unread) throw { code: "storeBusy" };
      return read;
    }
    if (cmd === "task_step_dates") return [];
    if (cmd === "task_doc_make") {
      disk.file = FILE;
      disk.body = args.body;
      return FILE;
    }
    if (cmd === "doc_write") {
      await disk.saving;
      disk.body = args.body;
      return null;
    }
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
    opening: null,
    saving: null,
  });
  disk.sheets = [];
  told.length = 0;
});

afterEach(() => {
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

it("are saved, and shown by the page still being read, which would not say them", async () => {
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
  asksSure(() => Promise.resolve(true));
  await new Promise<void>((gone, fail) => erasing(task, { clear: () => {}, gone, fail }));
  asksSure(null);
  expect(asideWords(`${KEY}\n`)).toBeUndefined();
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
