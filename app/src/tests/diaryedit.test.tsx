import { act, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Filed } from "../core";
import { setOpen } from "../plugins/host";
import Docs from "../ui/Docs";
import { diaryOpen } from "./carriedOpen";

const BOOK = "a3f1-0010";
const MONTH = "a3f1-0011";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    if (cmd === "doc_opened")
      return Promise.resolve({ body: "# Noviembre\n\n## Domingo 15\n\nPaseo.\n", print: "p" });
    if (cmd === "diary_of")
      return Promise.resolve({ book: BOOK, page: MONTH, day: "Lunes 16", open: false });
    if (cmd === "diary_newest") return Promise.resolve(MONTH);
    if (cmd === "plugin_sheet")
      return Promise.resolve({ plugin: "diary", kind: "diary", entry: "s.html", layout: "days" });
    return Promise.resolve(null);
  },
}));

vi.mock("../ui/Sheet", () => ({ default: () => <div data-testid="sheet" /> }));
vi.mock("../ui/Page", () => ({ default: () => <div data-testid="days" /> }));
vi.mock("../plugins/PluginSheet", () => ({ default: () => null, SheetBorder: () => null }));

const known: Filed[] = [
  {
    id: "01Z",
    file: BOOK,
    title: "Diario 2026",
    folder: null,
    archived: false,
    away: false,
    diary: true,
  },
  {
    id: "01N",
    file: MONTH,
    title: "Noviembre",
    folder: null,
    pageOf: "01Z",
    archived: false,
    away: false,
    diary: true,
  },
];

const shown = (visit: object) => (
  <Docs open={MONTH} visit={visit} known={known} onKept={vi.fn()} onError={vi.fn()} />
);

beforeEach(() => setOpen([diaryOpen]));
afterEach(() => setOpen(null));

describe("a diary month written as a document", () => {
  it("opens as any document with no diary plugin open, and as its days once one is", async () => {
    setOpen([]);
    render(shown({ named: "docs", doc: MONTH }));

    expect(await screen.findByTestId("sheet")).toBeTruthy();
    expect(screen.queryByTestId("days")).toBeNull();
    expect(screen.queryByText("Lunes 16")).toBeNull();

    act(() => setOpen([diaryOpen]));
    expect(await screen.findByTestId("days")).toBeTruthy();
    expect(screen.queryByTestId("sheet")).toBeNull();
  });

  it("shows neither while the plugins are still opening", async () => {
    setOpen(null);
    render(shown({ named: "docs", doc: MONTH }));
    await act(async () => {});

    expect(screen.queryByTestId("sheet")).toBeNull();
    expect(screen.queryByTestId("days")).toBeNull();

    act(() => setOpen([]));
    expect(await screen.findByTestId("sheet")).toBeTruthy();
  });

  it("heads this month with today as the core names it", async () => {
    render(shown({ named: "docs", doc: MONTH }));

    expect(await screen.findByText("Lunes 16")).toBeTruthy();
  });

  it("shows the days of the month and offers no way to edit it as a document", async () => {
    render(shown({ named: "docs", doc: MONTH }));

    expect(await screen.findByTestId("days")).toBeTruthy();
    expect(screen.queryByTestId("sheet")).toBeNull();
    expect(screen.queryByRole("button", { name: /editar|edit/i })).toBeNull();
    expect(document.querySelector("[data-side-turn]"), "the diary has no side column").toBeNull();
  });
});

describe("a diary year", () => {
  it("opens on its newest month and never shows the book's own page", async () => {
    const onDoc = vi.fn();
    render(
      <Docs
        open={BOOK}
        visit={{ named: "docs", doc: BOOK }}
        known={known}
        onDoc={onDoc}
        onKept={vi.fn()}
        onError={vi.fn()}
      />,
    );

    await waitFor(() => expect(onDoc).toHaveBeenCalledWith(MONTH));
    expect(screen.queryByTestId("days")).toBeNull();
    expect(screen.queryByTestId("sheet")).toBeNull();
  });
});
