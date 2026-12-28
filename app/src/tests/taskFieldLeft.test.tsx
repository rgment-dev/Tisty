import { render, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { complete, discard, type Task } from "../core";
import { leftUnsaved } from "../saving";
import TaskWords from "../ui/TaskWords";

const bodyOf = (name: string) => `# ${name}\n\n\`\`\`math\nx^2\n\`\`\`\n`;
const TABLED = "# uno\n\n| Cosa |\n| --- |\n| leche |\n";
const TABLED_DRAWN =
  '<h1 data-at="0-6"><span data-src="2-5">uno</span></h1>' +
  '<div class="table" data-at="7-34"><table><thead><tr><th>Cosa</th></tr></thead>' +
  "<tbody><tr><td>leche</td></tr></tbody></table></div>";
const DRAWN =
  '<h1 data-at="0-6"><span data-src="2-5">uno</span></h1>' +
  '<div class="math" data-at="7-26"><math><mi>x</mi></math></div>';

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  made: true,
  unread: false,
  hangs: false,
  hung: [] as (() => void)[],
  slow: 0,
  table: false,
  saving: 0,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args: Record<string, unknown>) => {
    ipc.calls.push({ cmd, args: args ?? {} });
    if (cmd === "task_doc_open")
      return Promise.resolve({
        file: ipc.made ? `t_${args.id}-0001` : "",
        body: ipc.table ? TABLED : bodyOf(String(args.id)),
        held: false,
      });
    if (cmd === "task_step_dates") return Promise.resolve([]);
    if (cmd === "piece_in_place") return Promise.resolve("x^2\n");
    if (cmd === "task_doc_make") return Promise.resolve({ file: `t_${args.id}-0001`, print: "p" });
    if (cmd === "doc_write")
      return new Promise((done) =>
        setTimeout(() => {
          ipc.calls.push({ cmd: "written", args: {} });
          done({ id: args.id, title: "", print: "p" });
        }, ipc.saving),
      );
    if (cmd === "table_written") return Promise.resolve({ heads: ["Cosa"], rows: [["leche"]] });
    if (cmd === "table_canon") return Promise.resolve(args.typed);
    if (cmd === "table_edit")
      return new Promise((done) =>
        setTimeout(() => done(String(args.body).replace("leche", "leche y pan")), ipc.slow),
      );
    if (cmd === "piece_put_back" && ipc.unread) return Promise.resolve(null);
    if (cmd === "piece_put_back" && ipc.hangs)
      return new Promise((done) => ipc.hung.push(() => done(null)));
    if (cmd === "piece_put_back")
      return new Promise((done) =>
        setTimeout(() => done(String(args.text).replace("x^2", String(args.now).trim())), ipc.slow),
      );
    if (cmd === "doc_drawn" || cmd === "doc_placed")
      return Promise.resolve(new TextEncoder().encode(ipc.table ? TABLED_DRAWN : DRAWN).buffer);
    return Promise.resolve(null);
  },
  convertFileSrc: (path: string) => path,
}));

const SOON = { timeout: 3000 };

const task = (id: string) => ({ id, title: id, status: "open" }) as unknown as Task;

const written = () =>
  ipc.calls
    .filter((one) => one.cmd === "doc_write")
    .map((one) => ({ id: one.args.id, body: one.args.body }));

const pageOf = async (container: HTMLElement) => {
  const frame = await waitFor(() => {
    const found = container.querySelector("iframe");
    expect(found?.srcdoc).toContain("<article");
    return found as HTMLIFrameElement;
  }, SOON);
  const page = frame.contentDocument as Document;
  page.open();
  page.write(frame.srcdoc);
  page.close();
  frame.dispatchEvent(new Event("load"));
  await waitFor(() =>
    expect(page.querySelector(".page")?.getAttribute("contenteditable")).toBe("true"),
  );
  return page;
};

const cellOpen = async (container: HTMLElement) => {
  const page = await pageOf(container);
  page
    .querySelector("td")
    ?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, detail: 1 }));
  const cell = await waitFor(() => {
    const found = page.querySelector<HTMLElement>(".table-input");
    expect(found).not.toBeNull();
    return found as HTMLElement;
  }, SOON);
  if ("value" in cell) cell.value = "leche y pan";
  else cell.textContent = "leche y pan";
  cell.dispatchEvent(new Event("input", { bubbles: true }));
};

const formulaOpen = async (container: HTMLElement) => {
  const page = await pageOf(container);
  page
    .querySelector("div.math math")
    ?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, detail: 1 }));
  const area = await waitFor(() => {
    const found = page.querySelector<HTMLTextAreaElement>(".in-place textarea");
    expect(found).not.toBeNull();
    return found as HTMLTextAreaElement;
  });
  area.value = "x^2+1";
  area.dispatchEvent(new Event("input", { bubbles: true }));
};

const page = (id: string) => (
  <TaskWords key={id} task={task(id)} onSettle={() => Promise.resolve(null)} onError={() => {}} />
);
const SAVED = [{ id: "t_uno-0001", body: bodyOf("uno").replace("x^2", "x^2+1") }];

beforeEach(async () => {
  ipc.hangs = false;
  for (const one of ipc.hung.splice(0)) one();
  await new Promise((done) => setTimeout(done, 20));
  ipc.calls = [];
  ipc.made = true;
  ipc.unread = false;
  ipc.hangs = false;
  Object.assign(ipc, { slow: 0, table: false, saving: 0 });
  localStorage.clear();
});

describe("a formula left open on a task's page", () => {
  it("is saved in its own page as another task comes in", async () => {
    const view = render(page("uno"));
    await formulaOpen(view.container);

    view.rerender(page("dos"));

    await waitFor(() => expect(written()).toEqual(SAVED), SOON);
  });

  it("is saved in its own page as the task is left", async () => {
    const view = render(page("uno"));
    await formulaOpen(view.container);

    view.unmount();

    await waitFor(() => expect(written()).toEqual(SAVED), SOON);
  });

  const order = () =>
    ipc.calls
      .map((one) => one.cmd)
      .filter((cmd) => ["doc_write", "complete", "discard"].includes(cmd));

  it("is saved in its own page before its task is completed", async () => {
    const view = render(page("uno"));
    await formulaOpen(view.container);

    await complete("uno");

    expect(written()).toEqual(SAVED);
    expect(order()).toEqual(["doc_write", "complete"]);
  });

  it.each([
    ["completed", "complete", complete, 0],
    ["discarded", "discard", discard, 0],
    ["completed once its days are asked for", "complete", complete, 20],
  ] as const)(
    "is saved before its task is %s, though its page closes with the press",
    async (_, cmd, closes, after) => {
      ipc.slow = 60;
      const view = render(page("uno"));
      await formulaOpen(view.container);

      const early = after === 0 ? closes("uno") : null;
      view.unmount();
      await new Promise((done) => setTimeout(done, after));
      await (early ?? closes("uno"));

      expect(written()).toEqual(SAVED);
      expect(order()).toEqual(["doc_write", cmd]);
      expect(await leftUnsaved()).toBe(false);
    },
  );

  it("is saved before the task its own is a part of is completed", async () => {
    Object.assign(ipc, { slow: 60, saving: 100 });
    const part = { ...task("uno"), part_of: "madre" };
    const view = render(<TaskWords task={part} onError={() => {}} />);
    await formulaOpen(view.container);

    await complete("madre");

    expect(written()).toEqual(SAVED);
    expect(order()).toEqual(["doc_write", "complete"]);
    const landed = ipc.calls
      .map((one) => one.cmd)
      .filter((cmd) => /^(written|complete)$/.test(cmd));
    expect(landed).toEqual(["written", "complete"]);
  });

  it("holds its task open for a moment at most when it does not answer", async () => {
    ipc.hangs = true;
    const view = render(page("uno"));
    await formulaOpen(view.container);
    const from = Date.now();

    await complete("uno");

    expect(Date.now() - from).toBeLessThan(4000);
    expect(order()).toEqual(["complete"]);
  });

  it("stays open, and is waited for by nobody, when another task is completed", async () => {
    ipc.hangs = true;
    const view = render(page("uno"));
    await formulaOpen(view.container);
    const from = Date.now();

    await complete("dos");

    expect(Date.now() - from).toBeLessThan(1000);
    const frame = view.container.querySelector("iframe");
    expect(frame?.contentDocument?.querySelector(".in-place textarea")).not.toBeNull();
  });

  it("is saved in its own page as Tisty closes", async () => {
    const view = render(page("uno"));
    await formulaOpen(view.container);

    expect(await leftUnsaved()).toBe(false);

    expect(written()).toEqual(SAVED);
  });

  it("is kept to recover when it reads wrong, though the page had no file when the task was opened", async () => {
    ipc.made = false;
    ipc.unread = true;
    const view = render(page("uno"));
    await formulaOpen(view.container);

    view.unmount();

    await waitFor(() => expect(JSON.stringify({ ...localStorage })).toContain("x^2+1"), SOON);
  });
});

describe("a cell left open on a task's page that goes", () => {
  const cell = [{ id: "t_uno-0001", body: TABLED.replace("leche", "leche y pan") }];

  it("is saved before its task is completed", async () => {
    Object.assign(ipc, { table: true, slow: 60 });
    const view = render(page("uno"));
    await cellOpen(view.container);

    const done = complete("uno");
    view.unmount();
    await done;

    expect(written()).toEqual(cell);
    const sent = ipc.calls.map((one) => one.cmd);
    expect(sent.indexOf("doc_write")).toBeLessThan(sent.indexOf("complete"));
  });

  it("is waited for as Tisty closes", async () => {
    Object.assign(ipc, { table: true, slow: 60 });
    const view = render(page("uno"));
    await cellOpen(view.container);
    view.unmount();

    expect(await leftUnsaved()).toBe(false);

    expect(written()).toEqual(cell);
  });
});
