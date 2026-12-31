import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Filed } from "../core";
import { t } from "../locales";
import { setOpen } from "../plugins/kept/opened";
import Docs from "../ui/Docs";
import { diaryOpen } from "./carriedOpen";

const BOOK = "a3f1-0010";
const MONTH = "a3f1-0011";

const ipc = vi.hoisted(() => ({ agents: "closed", sent: [] as { cmd: string; args: unknown }[] }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => {
    if (cmd === "doc_opened")
      return Promise.resolve({ body: "# Noviembre\n\n## Domingo 15\n\nPaseo.\n", print: "p" });
    if (cmd === "diary_policy" || cmd === "diary_policy_set") {
      ipc.sent.push({ cmd, args });
      if (cmd === "diary_policy_set") ipc.agents = args?.agents as string;
      return Promise.resolve({ agents: ipc.agents, asksFrom: null, behind: [], asks: [] });
    }
    if (cmd === "plugin_sheet")
      return Promise.resolve({ plugin: "diary", kind: "diary", entry: "s.html" });
    return Promise.resolve(null);
  },
}));

vi.mock("../ui/Sheet", () => ({ default: () => <div data-testid="sheet" /> }));
vi.mock("../plugins/running/PluginSheet", async (load) => ({
  ...(await load<typeof import("../plugins/running/PluginSheet")>()),
  default: () => <div data-testid="days" />,
}));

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

beforeEach(() => {
  ipc.agents = "closed";
  ipc.sent = [];
  setOpen([diaryOpen]);
});
afterEach(() => setOpen(null));

describe("a diary month written as a document", () => {
  it("opens as any document with no diary plugin open, and as its days once one is", async () => {
    setOpen([]);
    render(shown({ named: "docs", doc: MONTH }));

    expect(await screen.findByTestId("sheet")).toBeTruthy();
    expect(screen.queryByTestId("days")).toBeNull();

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

  it("shows the days of the month and offers no way to edit it as a document", async () => {
    render(shown({ named: "docs", doc: MONTH }));

    expect(await screen.findByTestId("days")).toBeTruthy();
    expect(screen.queryByTestId("sheet")).toBeNull();
    expect(screen.queryByRole("button", { name: /editar|edit/i })).toBeNull();
    expect(document.querySelector("[data-side-turn]"), "the diary has no side column").toBeNull();
  });
});

describe("a diary year", () => {
  it("is given to its plugin as any page of it, and leads nowhere by itself", async () => {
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

    expect(await screen.findByTestId("days")).toBeTruthy();
    expect(onDoc).not.toHaveBeenCalled();
  });
});

describe("who may read the diary", () => {
  it("is said over its sheet, and turned from there", async () => {
    render(shown({ named: "docs", doc: MONTH }));

    const door = await screen.findByRole("button", { name: t("diaryHidden") });
    await userEvent.click(door);
    await userEvent.click(await screen.findByText(t("diaryReachOpen")));

    expect(ipc.sent[ipc.sent.length - 1]).toEqual({
      cmd: "diary_policy_set",
      args: { agents: "open" },
    });
    const open = await screen.findByRole("button", { name: t("diaryOpen") });
    await userEvent.click(open);
    await userEvent.click(await screen.findByText(t("diaryReachClosed")));
    expect(ipc.sent[ipc.sent.length - 1]).toEqual({
      cmd: "diary_policy_set",
      args: { agents: "closed" },
    });
  });

  it("says the agents ask, never that it is hidden, while they do", async () => {
    ipc.agents = "ask";
    render(shown({ named: "docs", doc: MONTH }));

    expect(await screen.findByRole("button", { name: t("diaryAsks") })).toBeTruthy();
    expect(screen.queryByText(t("diaryHidden"))).toBeNull();
  });

  it("is not said over any other sheet", async () => {
    const other = known.map((one) => ({ ...one, diary: false }));
    render(
      <Docs
        open={MONTH}
        visit={{ named: "docs", doc: MONTH }}
        known={other}
        onKept={vi.fn()}
        onError={vi.fn()}
      />,
    );

    expect(await screen.findByTestId("days")).toBeTruthy();
    expect(screen.queryByText(t("diaryHidden"))).toBeNull();
  });
});
