import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { Asking } from "tisty-editor/edit";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { CATCHES, caughtBy } from "../dropped";
import { t } from "../locales";
import { queued } from "../saving";
import Sheet from "../ui/Sheet";

const core = vi.hoisted(() => ({
  held: new Map<string, Promise<void>>(),
  fails: new Set<string>(),
  waits: new Map<string, Promise<void>>(),
  pieces: [] as string[],
}));

const drawnOf = (body: string) => {
  let at = 0;
  let drawn = "";
  for (const block of body.split(/(?<=\n)\n/)) {
    const said = block.replace(/\n$/, "");
    const [from, to] = [at, at + block.length];
    const span = (skip: number) =>
      `<span data-src="${from + skip}-${from + said.length}">${said.slice(skip)}</span>`;
    if (said.startsWith("# ")) drawn += `<h1 data-at="${from}-${to}">${span(2)}</h1>`;
    else if (said.startsWith("- ["))
      drawn +=
        `<ul data-at="${from}-${to}"><li class="task" data-at="${from}-${to}">` +
        `<span class="check" data-done="false"></span>${span(6)}</li></ul>`;
    else if (said.startsWith("| "))
      drawn +=
        `<div class="table" data-at="${from}-${to}"><table><thead><tr><th>Hecho` +
        `<button type="button" data-asked="table" data-act="column" data-row="-1" data-column="0"></button></th></tr></thead>` +
        `<tbody><tr data-row="0"><td><button type="button" data-asked="table" data-act="toggle" data-row="0" data-column="0" data-to="1"></button></td></tr></tbody></table></div>`;
    else if (said) drawn += `<p data-at="${from}-${to}">${span(0)}</p>`;
    at += block.length + 1;
  }
  return drawn;
};

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string, args: { body?: string; from?: { file: string } }) => {
    await core.waits.get(cmd);
    if (cmd === "view_piece") core.pieces.push(args.from?.file ?? "");
    if (cmd === "doc_placed" || cmd === "doc_drawn") {
      const body = args.body ?? "";
      await core.held.get(body);
      if (core.fails.has(body)) throw new Error("not drawn");
      return new TextEncoder().encode(drawnOf(body)).buffer;
    }
    if (cmd === "table_edit") return `${args.body ?? ""}edited\n`;
    if (cmd === "table_written") return { heads: ["Hecho"], rows: [["leche"]] };
    return null;
  },
  convertFileSrc: (path: string) => path,
}));

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
  writeText: async () => core.waits.get("copied"),
  writeHtml: async () => core.waits.get("copied"),
}));

const A = "# Alfa\n\nleche\n";
const B = "# Beta\n\nhuevos\n";
const LOST = t("keyNoPlace");

const drawnLater = (body: string) => {
  let draw: () => void = () => undefined;
  core.held.set(
    body,
    new Promise((done) => {
      draw = done;
    }),
  );
  return () => act(async () => draw());
};

const rests = () => act(() => new Promise((done) => setTimeout(done, 60)));

const desk = () => {
  const heard = {
    writes: [] as [string, string][],
    keeps: [] as [string, string][],
    asides: [] as [string, string][],
    told: [] as unknown[],
  };
  const asking = {
    kinds: [],
    ask: () => {},
    lost: (notice: string) => heard.told.push(notice),
  } as unknown as Asking;
  const sheet = (file: string, value: string, reading = false) => (
    <Sheet
      file={file}
      reading={reading}
      value={value}
      label={file}
      asking={asking}
      onKeep={(words) => heard.keeps.push([file, words])}
      onAside={(words) => heard.asides.push([file, words])}
      onWrite={(words) => heard.writes.push([file, words])}
    />
  );
  return { heard, sheet };
};

const frameOf = (within: HTMLElement) =>
  waitFor(() => {
    const frame = within.querySelector("iframe");
    expect(frame?.srcdoc).toContain("<article");
    return frame as HTMLIFrameElement;
  });

const loaded = (frame: HTMLIFrameElement) => {
  const page = frame.contentDocument as Document;
  page.open();
  page.write(frame.srcdoc);
  page.close();
  frame.dispatchEvent(new Event("load"));
  return page;
};

const pageOf = (page: Document) => page.querySelector(".page") as HTMLElement;

const written = (page: Document) =>
  waitFor(() => expect(pageOf(page).getAttribute("contenteditable")).toBe("true"));

const shown = async (body: string) => {
  const { heard, sheet } = desk();
  const view = render(sheet("a.md", body));
  const page = loaded(await frameOf(view.container));
  await written(page);
  return { heard, sheet, view, page };
};

const keyed = (page: Document, key: string, held: KeyboardEventInit = {}) => {
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...held });
  page.body.dispatchEvent(event);
  return event.defaultPrevented;
};

const typed = (page: Document, data: string) => {
  const words = page.querySelector(".page p span")?.firstChild as Text;
  page.getSelection()?.collapse(words, words.length);
  if (keyed(page, data)) return;
  pageOf(page).dispatchEvent(
    new InputEvent("beforeinput", {
      ...{ inputType: "insertText", data, bubbles: true, cancelable: true },
    }),
  );
};

const pressed = (page: Document, selector: string) =>
  page
    .querySelector(selector)
    ?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));

const NOTHING = { writes: [], keeps: [], asides: [], told: [] };

beforeEach(() => {
  core.held.clear();
  core.fails.clear();
  core.waits.clear();
  core.pieces = [];
});

describe("the page of a document already left, in sight until the next one is drawn", () => {
  it("writes its keys in neither document and says so once, when the next one is seen", async () => {
    const { heard, sheet, view, page } = await shown(A);
    const draw = drawnLater(B);
    view.rerender(sheet("b.md", B));
    for (const key of "xyz") typed(page, key);
    await rests();
    expect(heard).toEqual(NOTHING);

    await draw();
    await written(page);

    expect(heard).toEqual({ ...NOTHING, told: [LOST] });
    expect(pageOf(page).textContent).toBe("Betahuevos");
    typed(page, "s");
    expect(heard.writes).toEqual([["b.md", B.replace("huevos", "huevoss")]]);
    await rests();
    expect(heard.told).toEqual([LOST]);
  });

  it("says nothing when no key was pressed that writes", async () => {
    const { heard, sheet, view, page } = await shown(A);
    const draw = drawnLater(B);
    view.rerender(sheet("b.md", B));
    expect(["Shift", "ArrowDown", "Escape"].map((key) => keyed(page, key))).toEqual([
      false,
      false,
      false,
    ]);
    expect(keyed(page, "k", { ctrlKey: true })).toBe(false);

    await draw();
    await written(page);
    await rests();

    expect(heard).toEqual(NOTHING);
  });

  it("says nothing of a key on a page that was only read, though the next one is written", async () => {
    const { heard, sheet } = desk();
    const view = render(sheet("a.md", A, true));
    const page = loaded(await frameOf(view.container));
    await rests();
    const draw = drawnLater(B);
    view.rerender(sheet("b.md", B));
    expect(keyed(page, " ")).toBe(false);
    await draw();
    await written(page);
    expect(heard).toEqual(NOTHING);
  });

  it("says so of a key on a page that was written, though the next one is only read", async () => {
    const { heard, sheet, view, page } = await shown(A);
    const draw = drawnLater(B);
    view.rerender(sheet("b.md", B, true));
    typed(page, "x");
    await draw();
    await rests();
    expect(heard).toEqual({ ...NOTHING, told: [LOST] });
  });

  it("answers nothing by hand, and the next one does", async () => {
    const { sheet, view, page } = await shown(A);
    const draw = drawnLater(B);
    view.rerender(sheet("b.md", B));
    expect(pageOf(page).hasAttribute("inert")).toBe(true);
    await draw();
    await written(page);
    expect(pageOf(page).hasAttribute("inert")).toBe(false);
  });

  it.each([
    ["a box", "# Alfa\n\n- [ ] pan\n", "# Beta\n\n- [ ] sal\n", ".check"],
    [
      "a cell",
      "# Alfa\n\n| Hecho |\n| --- |\n| [ ] |\n",
      "# Beta\n\n| Hecho |\n| --- |\n| [ ] |\n",
      "[data-act=toggle]",
    ],
  ])("ticks %s of neither document", async (_, first, next, box) => {
    const { heard, sheet, view, page } = await shown(first);
    const draw = drawnLater(next);
    view.rerender(sheet("b.md", next));
    pressed(page, box);
    await rests();
    await draw();
    await written(page);
    await rests();
    expect(heard).toEqual(NOTHING);
  });

  it("closes the menu of its table, whose columns the next one may have too", async () => {
    const table = "\n\n| Hecho |\n| --- |\n| [ ] |\n";
    const { heard, sheet, view, page } = await shown(`# Alfa${table}`);
    pressed(page, "[data-act=column]");
    await screen.findByRole("menu");
    view.rerender(sheet("b.md", `# Beta${table}`));
    await written(page);
    expect(screen.queryByRole("menu")).toBeNull();
    expect(heard).toEqual(NOTHING);
  });

  it("takes no file for the next one", async () => {
    const { heard, sheet, view, page } = await shown(A);
    const draw = drawnLater(B);
    view.rerender(sheet("b.md", B));
    const room = view.container.firstElementChild as HTMLElement;
    act(() => expect(caughtBy(room)?.("![](foto.png)")).toBe(true));
    await draw();
    await written(page);
    expect(heard).toEqual({ ...NOTHING, keeps: [["a.md", `${A}\n![](foto.png)\n`]] });
    act(() => void caughtBy(room)?.("![](foto.png)"));
    expect(heard.writes).toEqual([["b.md", `${B}\n![](foto.png)\n`]]);
  });

  it("is of no document either when it loads once the next one is asked for", async () => {
    const { heard, sheet } = desk();
    const view = render(sheet("a.md", A));
    const frame = await frameOf(view.container);
    const draw = drawnLater(B);
    view.rerender(sheet("b.md", B));
    const page = loaded(frame);
    await rests();
    expect(pageOf(page).textContent).toBe("Alfaleche");
    typed(page, "x");
    expect(heard).toEqual(NOTHING);

    await draw();
    await written(page);
    typed(page, "s");
    expect(heard).toEqual({
      ...NOTHING,
      told: [LOST],
      writes: [["b.md", B.replace("huevos", "huevoss")]],
    });
  });

  it("is of no document when it is drawn just as the next one is asked for", async () => {
    const { heard, sheet, view, page } = await shown("# Zeta\n\nuno\n");
    const room = view.container.firstElementChild as HTMLElement;
    let draw: () => void = () => undefined;
    core.held.set(
      A,
      new Promise((done) => {
        draw = done;
      }),
    );
    view.rerender(sheet("a.md", A));
    await rests();
    const next = drawnLater(B);
    await act(async () => {
      draw();
      for (let turn = 0; turn < 60; turn++) await Promise.resolve();
      view.rerender(sheet("b.md", B));
    });
    await rests();
    expect(pageOf(page).textContent).toBe("Alfaleche");
    expect(pageOf(page).hasAttribute("inert")).toBe(true);
    typed(page, "x");
    const landing = caughtBy(room);
    act(() => expect(caughtBy(room)?.("![](foto.png)")).toBe(false));
    await rests();
    expect(heard).toEqual(NOTHING);
    await next();
    await written(page);
    act(() => expect(landing?.("![](foto.png)")).toBe(false));
    expect(heard).toEqual({ ...NOTHING, told: [LOST] });
  });

  it("writes again only on its own new page when the person comes back before the next is drawn", async () => {
    const { heard, sheet, view, page } = await shown(A);
    drawnLater(B);
    view.rerender(sheet("b.md", B));
    const draw = drawnLater(A);
    view.rerender(sheet("a.md", A));
    typed(page, "x");
    await rests();
    expect(heard).toEqual(NOTHING);
    await draw();
    await written(page);
    typed(page, "s");
    expect(heard).toEqual({
      ...NOTHING,
      told: [LOST],
      writes: [["a.md", A.replace("leche", "leches")]],
    });
  });

  it("is told apart from the next one even when both say the same", async () => {
    const { heard, sheet, view, page } = await shown(A);
    const draw = drawnLater(A);
    view.rerender(sheet("b.md", A));
    typed(page, "x");
    await rests();
    expect(heard).toEqual(NOTHING);
    await draw();
    await written(page);
    typed(page, "s");
    expect(heard.writes).toEqual([["b.md", A.replace("leche", "leches")]]);
  });

  it("leaves nothing to write on when the next one cannot be drawn", async () => {
    const { heard, sheet, view, page } = await shown(A);
    core.fails.add(B);
    view.rerender(sheet("b.md", B));
    await screen.findByText(t("pageUndrawn"));
    keyed(page, "x");
    await rests();
    expect(pageOf(page).getAttribute("contenteditable")).not.toBe("true");
    expect(heard.writes).toEqual([]);
    expect(heard.keeps).toEqual([]);
  });
});

it("keeps every key while the same document is drawn again", async () => {
  const { heard, sheet, view, page } = await shown(A);
  const more = `${A}\nde un agente\n`;
  const draw = drawnLater(more);
  view.rerender(sheet("a.md", more));
  typed(page, "s");
  await draw();
  await rests();
  expect(heard.writes[heard.writes.length - 1]).toEqual(["a.md", more.replace("leche", "leches")]);
  expect(heard.told).toEqual([]);
  expect(pageOf(page).hasAttribute("inert")).toBe(false);
});

const answeredLater = (cmd: string) => {
  let answer: () => void = () => undefined;
  core.waits.set(
    cmd,
    new Promise((done) => {
      answer = done;
    }),
  );
  return () => act(async () => answer());
};

const PHOTO = "![](foto.png)";
const WITH_TABLE = "# Alfa\n\n| Hecho |\n| --- |\n| leche |\n";

const chosen = (page: Document, from: number, to: number) => {
  const words = page.querySelector(".page p span")?.firstChild as Text;
  page.getSelection()?.setBaseAndExtent(words, from, words, to);
  page.dispatchEvent(new Event("selectionchange"));
};

const fieldOn = async (page: Document) => {
  const { Range } = page.defaultView as Window & typeof globalThis;
  Range.prototype.getBoundingClientRect ??= () => new DOMRect();
  chosen(page, 0, 5);
  const key = { key: "k", code: "KeyK", ctrlKey: true, bubbles: true, cancelable: true };
  pageOf(page).dispatchEvent(new KeyboardEvent("keydown", key));
  await rests();
  return page.querySelector(".page-address") as HTMLInputElement;
};

const entered = (field: HTMLInputElement) => {
  field.value = "https://tisty.app";
  field.dispatchEvent(
    new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
  );
};

const menuOn = async (page: Document, selector: string) => {
  await act(async () => {
    page
      .querySelector(selector)
      ?.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
  });
};

const picks = async (name: RegExp) => {
  const one = await screen.findByRole("menuitem", { name });
  await act(async () => fireEvent.click(one));
};

const roomOf = (within: HTMLElement) => within.firstElementChild as HTMLElement;

describe("what starts in a document that is left before it ends", () => {
  it.each([
    ["while the next one is on its way", false],
    ["once the next one is drawn", true],
  ])("closes the field of a link and writes it nowhere, %s", async (_, drawn) => {
    const { heard, sheet, view, page } = await shown(A);
    const field = await fieldOn(page);
    const draw = drawnLater(B);
    view.rerender(sheet("b.md", B));
    if (drawn) await draw();
    await rests();
    expect(page.querySelector(".page-address")).toBeNull();
    entered(field);
    await rests();
    expect(heard).toEqual(NOTHING);
  });

  it("opens its table as Markdown from its own document", async () => {
    const { sheet, view, page } = await shown(WITH_TABLE);
    let saved: () => void = () => undefined;
    void queued("a.md", () => new Promise<void>((done) => (saved = done)));
    pressed(page, "[data-act='column']");
    await picks(new RegExp(t("tableAsMarkdown")));
    view.rerender(sheet("b.md", B));
    await written(page);
    await act(async () => saved());
    await waitFor(() => expect(core.pieces).toEqual(["a.md"]));
  });

  it("takes a file let go on its page, though the next one is asked for by then", async () => {
    const { heard, sheet, view, page } = await shown(A);
    const draw = drawnLater(B);
    view.rerender(sheet("b.md", B));
    const landing = caughtBy(roomOf(view.container));
    await draw();
    await written(page);
    act(() => expect(landing?.(PHOTO)).toBe(true));
    expect(heard).toEqual({ ...NOTHING, keeps: [["a.md", `${A}\n${PHOTO}\n`]] });
  });

  it("takes a file that is kept once the next one is drawn, or once its sheet is gone", async () => {
    const { heard, sheet, view, page } = await shown(A);
    const first = caughtBy(roomOf(view.container));
    const second = caughtBy(roomOf(view.container));
    view.rerender(sheet("b.md", B));
    await written(page);
    act(() => expect(first?.(PHOTO)).toBe(true));
    view.unmount();
    expect(second?.("![](otra.png)")).toBe(true);
    const once = `${A}\n${PHOTO}\n`;
    expect(heard).toEqual({
      ...NOTHING,
      keeps: [
        ["a.md", once],
        ["a.md", `${once}\n![](otra.png)\n`],
      ],
    });
  });

  it("refuses a file kept once a page lent its seat is gone, so it is told", async () => {
    const heard: string[] = [];
    const seat = { current: null };
    const view = render(
      <Sheet
        file="unwritten:t1"
        seat={seat}
        value={A}
        label="t1"
        onKeep={(words) => heard.push(words)}
        onAside={() => {}}
        onWrite={(words) => heard.push(words)}
      />,
    );
    await written(loaded(await frameOf(view.container)));
    const landing = caughtBy(roomOf(view.container));
    view.unmount();
    expect(landing?.(PHOTO)).toBe(false);
    expect(heard).toEqual([]);
  });

  it("takes a file let go on its page though the next one only reads, which takes none", async () => {
    const { heard, sheet, view, page } = await shown(A);
    const draw = drawnLater(B);
    view.rerender(sheet("b.md", B, true));
    const room = roomOf(view.container);
    expect(room.hasAttribute(CATCHES)).toBe(true);
    act(() => expect(caughtBy(room)?.(PHOTO)).toBe(true));
    await draw();
    await waitFor(() => expect(pageOf(page).textContent).toBe("Betahuevos"));
    await rests();
    expect(room.hasAttribute(CATCHES)).toBe(false);
    expect(caughtBy(room)).toBeNull();
    expect(heard).toEqual({ ...NOTHING, keeps: [["a.md", `${A}\n${PHOTO}\n`]] });
  });

  it("refuses a file let go on a page that was only read, so it is told", async () => {
    const { heard, sheet } = desk();
    const view = render(sheet("a.md", A, true));
    loaded(await frameOf(view.container));
    drawnLater(B);
    await rests();
    view.rerender(sheet("b.md", B));
    expect(caughtBy(roomOf(view.container))?.(PHOTO)).toBe(false);
    expect(heard).toEqual(NOTHING);
  });

  it.each([
    ["its words are read", "table_written"],
    ["they are copied", "copied"],
  ])("ends the cut of a cell in its own table when it is left before %s", async (_, cmd) => {
    const { heard, sheet, view, page } = await shown(WITH_TABLE);
    await menuOn(page, "td");
    const answer = answeredLater(cmd);
    await picks(new RegExp(t("tableCellCut")));
    view.rerender(sheet("b.md", WITH_TABLE.replace("Alfa", "Beta")));
    await written(page);
    await answer();
    await rests();
    expect(heard).toEqual({ ...NOTHING, keeps: [["a.md", `${WITH_TABLE}edited\n`]] });
  });

  it.each([
    ["while the next one is on its way", false],
    ["once the next one is drawn", true],
  ])("leaves the words cut from its page whole where they were, %s", async (_, drawn) => {
    const { heard, sheet, view, page } = await shown(A);
    chosen(page, 0, 5);
    await menuOn(page, ".page p span");
    const answer = answeredLater("copied");
    await picks(new RegExp(`^${t("cutIt")}`));
    const draw = drawnLater(B);
    view.rerender(sheet("b.md", B));
    if (drawn) await draw();
    await answer();
    await rests();
    expect(heard).toEqual(NOTHING);
  });
});

describe("what starts in a document that is still the one shown when it ends", () => {
  it("writes its link", async () => {
    const { heard, page } = await shown(A);
    entered(await fieldOn(page));
    await rests();
    expect(heard.writes).toEqual([["a.md", "# Alfa\n\n[leche](https://tisty.app)\n"]]);
  });

  it("cuts its words and its cells", async () => {
    const words = await shown(A);
    chosen(words.page, 0, 5);
    await menuOn(words.page, ".page p span");
    await picks(new RegExp(`^${t("cutIt")}`));
    await rests();
    expect(words.heard.writes.map(([, said]) => said).join("")).not.toContain("leche");
    expect(words.heard.writes).toHaveLength(1);
    words.view.unmount();

    const cells = await shown(WITH_TABLE);
    await menuOn(cells.page, "td");
    await picks(new RegExp(t("tableCellCut")));
    await rests();
    expect(cells.heard.writes).toEqual([["a.md", `${WITH_TABLE}edited\n`]]);
  });

  it("takes a file kept late, though its page is drawn again meanwhile", async () => {
    const { heard, sheet, view } = await shown(A);
    const landing = caughtBy(roomOf(view.container));
    const longer = `${A}\npan\n`;
    drawnLater(longer);
    view.rerender(sheet("a.md", longer));
    act(() => expect(landing?.(PHOTO)).toBe(true));
    expect(heard.writes).toEqual([["a.md", `${longer}\n${PHOTO}\n`]]);
  });
});
