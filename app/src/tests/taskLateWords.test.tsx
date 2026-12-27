import { act, cleanup, render, screen } from "@testing-library/react";
import { useLayoutEffect } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Task } from "../core";
import { letDraftGo } from "../drafts";
import { asideForgotten, asideWords } from "../keptAside";
import { cut } from "../saving";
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
  opening: null as Promise<void> | null,
  saving: null as Promise<void> | null,
  sheets: [] as Sheeted[],
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string, args: Record<string, string>) => {
    if (cmd === "task_doc_open") {
      const read = { file: disk.file, body: disk.body, held: disk.held };
      await disk.opening;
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
  Object.assign(disk, { file: FILE, body: WAS, held: false, opening: null, saving: null });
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

it.each([
  ["is still being read", false],
  ["was written on and closed again", true],
])("are kept aside and told once when the page opened since %s", async (_, closed) => {
  const first = await opened();
  const { onKeep } = last();
  first.unmount();
  let read: () => void = () => undefined;
  if (closed) {
    const second = await opened();
    await typed(NEWER);
    second.unmount();
  } else {
    disk.opening = new Promise((done) => {
      read = done;
    });
    render(<TaskWords task={task} onError={(e) => told.push(e)} />);
  }
  await rests();
  onKeep(LATE, WAS);
  expect(asideWords(`${KEY}\n`)).toBe(LATE);
  await act(async () => read());
  await rests();
  expect(disk.body).toBe(closed ? NEWER : WAS);
  expect(told).toHaveLength(1);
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
  const done = { ...task, status: "done" } as Task;
  again.rerender(<TaskWords task={done} onError={(e) => told.push(e)} />);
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
