import { act, render, screen, waitFor } from "@testing-library/react";
import type { Asking } from "tisty-editor/edit";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { caughtBy } from "../dropped";
import { t } from "../locales";
import Sheet from "../ui/Sheet";

const core = vi.hoisted(() => ({
  held: new Map<string, Promise<void>>(),
  fails: new Set<string>(),
  written: null as Promise<void> | null,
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
  invoke: async (cmd: string, args: { body?: string; text?: string }) => {
    if (cmd === "doc_placed" || cmd === "doc_drawn") {
      const body = args.body ?? "";
      await core.held.get(body);
      if (core.fails.has(body)) throw new Error("not drawn");
      return new TextEncoder().encode(drawnOf(body)).buffer;
    }
    if (cmd === "table_edit") return `${args.text ?? ""}edited\n`;
    if (cmd === "table_written") return { heads: ["Hecho"], rows: [["[ ]"]] };
    return null;
  },
  convertFileSrc: (path: string) => path,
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
    expect(caughtBy(room)?.("![](foto.png)")).toBe(false);
    await draw();
    await written(page);
    expect(heard.writes).toEqual([]);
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
    let draw: () => void = () => undefined;
    core.held.set(
      A,
      new Promise((done) => {
        draw = done;
      }),
    );
    view.rerender(sheet("a.md", A));
    await rests();
    drawnLater(B);
    await act(async () => {
      draw();
      for (let turn = 0; turn < 60; turn++) await Promise.resolve();
      view.rerender(sheet("b.md", B));
    });
    await rests();
    expect(pageOf(page).textContent).toBe("Alfaleche");
    expect(pageOf(page).hasAttribute("inert")).toBe(true);
    typed(page, "x");
    await rests();
    expect(heard).toEqual(NOTHING);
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
