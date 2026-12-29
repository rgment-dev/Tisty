import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Task } from "../core";
import { draftOf, keepDraft, letDraftGo, stepKey, taskDraftsGo, taskKey } from "../drafts";
import { cut, settledFor } from "../saving";
import Detail from "../ui/Detail";
import TaskWords from "../ui/TaskWords";

type Page = { file: string; body: string; held: boolean; print: string };

type Sheeted = { file?: string; value: string; onWrite: (text: string) => void };

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  pages: {} as Record<string, Page>,
  refuse: undefined as string | undefined,
  writes: null as (() => void)[] | null,
  woven: "",
  sheets: [] as Sheeted[],
}));

const TEXTS: Record<string, string> = { s1: "Uno", s2: "Dos" };

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args: Record<string, unknown>) => {
    ipc.calls.push({ cmd, args: args ?? {} });
    const step = args?.step as string;
    if (cmd === "task_doc_open") {
      const none = { file: "", body: `# ${TEXTS[step]}\n`, held: false, print: "" };
      return Promise.resolve(ipc.pages[step] ?? none);
    }
    if (cmd === "task_doc_make") {
      const file = `f-${step}`;
      ipc.pages[step] = { file, body: String(args.body), held: false, print: "made" };
      return Promise.resolve({ file, print: "made" });
    }
    if (cmd === "task_layers") {
      const steps = Object.keys(TEXTS).map((id) => {
        const { file, print } = ipc.pages[id] ?? {};
        const page = file && { file, words: "", links: [], print };
        const none = { notes: 0, prs: 0, branches: 0, issues: 0, pending: 0 };
        return { id, stage: page ? "doing" : "todo", page, ...none };
      });
      return Promise.resolve({ steps, upNext: [] });
    }
    if (cmd === "doc_write") {
      const page = Object.values(ipc.pages).find((one) => one.file === args.id);
      if (ipc.refuse) return Promise.reject({ code: ipc.refuse });
      if (page && args.since !== page.print)
        return Promise.reject({ code: "documentMoved", name: page.file });
      const done = () => {
        if (page) Object.assign(page, { body: args.body, print: "written" });
        return { print: "written" };
      };
      const writes = ipc.writes;
      if (writes) return new Promise((ok) => writes.push(() => ok(done())));
      return Promise.resolve(done());
    }
    if (cmd === "task_doc_merge") {
      Object.assign(ipc.pages[step], { body: ipc.woven || args.mine, print: "woven" });
      return Promise.resolve(true);
    }
    return Promise.resolve(null);
  },
}));

vi.mock("../ui/Sheet", () => ({
  default: (props: Sheeted) => {
    ipc.sheets.push(props);
    return <p>{`sheet:${props.value}`}</p>;
  },
}));

const task = {
  id: "one",
  title: "Rina's booster",
  status: "open",
  steps: [
    { id: "s1", text: "Uno" },
    { id: "s2", text: "Dos" },
  ],
} as unknown as Task;

const KEYS = [taskKey("one"), stepKey("one", "s1"), stepKey("one", "s2")];

const sent = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);
const sheet = () => ipc.sheets[ipc.sheets.length - 1];
const typing = (words: string) => act(async () => sheet().onWrite(words));
const blur = () => act(async () => void window.dispatchEvent(new Event("blur")));
const words = (step: string, print?: string) => (
  <TaskWords key={step} task={task} step={step} print={print} onError={() => {}} />
);
const shows = (value: string) => waitFor(() => expect(sheet()?.value).toBe(value));

const paged = (step: string, body: string): Page => ({
  file: `f-${step}`,
  body,
  held: false,
  print: `p-${step}`,
});

beforeEach(() => {
  ipc.calls = [];
  ipc.pages = {};
  ipc.refuse = undefined;
  ipc.writes = null;
  ipc.woven = "";
  ipc.sheets = [];
  for (const key of KEYS) letDraftGo(key);
});

afterEach(() => {
  for (const release of ipc.writes ?? []) release();
  cleanup();
  for (const key of KEYS) cut(key);
});

describe("the details of a step", () => {
  it("make nothing by being looked at", async () => {
    render(words("s1"));
    await shows("");
    await blur();
    cleanup();

    expect(sent("task_doc_open")[0].args).toMatchObject({ id: "one", step: "s1" });
    expect(sent("task_doc_make")).toHaveLength(0);
    expect(sent("doc_write")).toHaveLength(0);
    expect(sheet().file).toBe("unwritten:one/s1");
  });

  it("do not show the title of their page", async () => {
    ipc.pages.s1 = paged("s1", "# Uno\n\nalpha\n");

    render(words("s1"));

    expect(await screen.findByText("sheet:alpha")).toBeTruthy();
    expect(screen.queryByText(/# Uno/)).toBeNull();
  });

  it("make their page with the first words under the title, and write the next ones into it", async () => {
    render(words("s1"));
    await shows("");

    await typing("first\n");
    await blur();
    await waitFor(() => expect(sent("task_doc_make")).toHaveLength(1));
    expect(sent("task_doc_make")[0].args).toEqual({
      id: "one",
      step: "s1",
      body: "# Uno\nfirst\n",
    });
    expect(sent("doc_write")).toHaveLength(0);

    await typing("first\nsecond\n");
    await blur();

    await waitFor(() => expect(sent("doc_write")).toHaveLength(1));
    expect(sent("doc_write")[0].args).toMatchObject({
      id: "f-s1",
      body: "# Uno\nfirst\nsecond\n",
      since: "made",
    });
    expect(sent("task_doc_make")).toHaveLength(1);
  });

  it("put their step under way as soon as the first words are kept", async () => {
    const nothing = () => {};
    render(
      <Detail
        task={{ ...task, layered: true, tags: [], log: [] }}
        lists={[]}
        known={[]}
        expanded
        onCollapse={nothing}
        onPatch={nothing}
        onComplete={nothing}
        onDiscard={nothing}
        onReopen={nothing}
        onStillOpen={nothing}
        onErase={nothing}
        onFold={nothing}
        onReadAs={nothing}
        onClose={nothing}
        onError={nothing}
      />,
    );
    await userEvent.click(await screen.findByRole("button", { name: /1 · Uno/ }));
    await waitFor(() =>
      expect(sent("task_doc_open").some((one) => one.args.step === "s1")).toBe(true),
    );
    await shows("");
    const asked = sent("task_layers").length;

    await typing("first\n");
    await blur();
    await waitFor(() => expect(sent("task_layers")).toHaveLength(asked + 1));

    await typing("first\nsecond\n");
    await blur();
    await waitFor(() => expect(sent("doc_write")).toHaveLength(1));
    expect(sent("task_layers")).toHaveLength(asked + 1);
  });

  it("stay with the step that was left when another one is opened before they are saved", async () => {
    ipc.pages.s1 = paged("s1", "# Uno\n\nalpha\n");
    ipc.pages.s2 = paged("s2", "# Dos\n\nbeta\n");
    const view = render(words("s1"));
    await shows("alpha\n");

    await typing("alpha, typed\n");
    view.rerender(words("s2"));
    await shows("beta\n");
    await blur();

    await waitFor(() => expect(sent("doc_write")).toHaveLength(1));
    expect(sent("doc_write")[0].args).toMatchObject({
      id: "f-s1",
      body: "# Uno\n\nalpha, typed\n",
    });
    expect(ipc.pages.s2.body).toBe("# Dos\n\nbeta\n");
  });

  it("make the page of the step that was left when it had none", async () => {
    const view = render(words("s1"));
    await shows("");

    await typing("for uno\n");
    view.rerender(words("s2"));
    await shows("");

    await waitFor(() => expect(sent("task_doc_make")).toHaveLength(1));
    expect(sent("task_doc_make")[0].args).toMatchObject({ step: "s1", body: "# Uno\nfor uno\n" });
  });

  it("keep both what is typed and what an agent wrote meanwhile", async () => {
    const base = "# Uno\n\nalpha\n\nbeta\n";
    ipc.pages.s1 = paged("s1", base);
    const view = render(words("s1", "p-s1"));
    await shows("alpha\n\nbeta\n");

    await typing("alpha mine\n\nbeta\n");
    Object.assign(ipc.pages.s1, { body: "# Uno\n\nalpha\n\nbeta agent\n", print: "agent" });
    ipc.woven = "# Uno\n\nalpha mine\n\nbeta agent\n";
    view.rerender(words("s1", "agent"));

    await shows("alpha mine\n\nbeta agent\n");
    expect(sent("task_doc_merge").map((one) => one.args)).toEqual([
      expect.objectContaining({
        id: "one",
        step: "s1",
        base,
        mine: "# Uno\n\nalpha mine\n\nbeta\n",
      }),
    ]);
    expect(ipc.pages.s1.body).toBe("# Uno\n\nalpha mine\n\nbeta agent\n");
  });

  it("are not read again for a print of their own save", async () => {
    ipc.pages.s1 = paged("s1", "# Uno\n\nalpha\n");
    const view = render(words("s1", "p-s1"));
    await shows("alpha\n");
    await typing("alpha, typed\n");
    await blur();
    await waitFor(() => expect(sent("doc_write")).toHaveLength(1));
    const reads = sent("task_doc_open").length;

    view.rerender(words("s1", "written"));
    await act(async () => void (await new Promise((done) => setTimeout(done, 20))));

    expect(sent("task_doc_open")).toHaveLength(reads);
  });

  it("are waited for before their task closes", async () => {
    ipc.pages.s1 = paged("s1", "# Uno\n\nalpha\n");
    render(words("s1"));
    await shows("alpha\n");
    const writes: (() => void)[] = [];
    ipc.writes = writes;
    await typing("alpha, typed\n");

    let closed = false;
    const closing = settledFor("one").then(() => {
      closed = true;
    });
    await waitFor(() => expect(writes).toHaveLength(1));
    await new Promise((done) => setTimeout(done, 20));
    expect(closed).toBe(false);

    await act(async () => writes[0]());
    await closing;
    expect(ipc.pages.s1.body).toBe("# Uno\n\nalpha, typed\n");
  });

  it("leave a draft under their step when a save fails, and bring it back when opened", async () => {
    ipc.pages.s1 = paged("s1", "# Uno\n\nalpha\n");
    render(words("s1"));
    await shows("alpha\n");
    ipc.refuse = "internal";
    await typing("alpha, unsaved\n");
    await blur();

    await waitFor(() =>
      expect(draftOf(stepKey("one", "s1"))).toMatchObject({
        words: "alpha, unsaved\n",
        base: "alpha\n",
      }),
    );
    expect(draftOf(taskKey("one"))).toBeUndefined();
    cleanup();
    ipc.refuse = undefined;
    ipc.sheets = [];
    render(words("s1"));

    await shows("alpha, unsaved\n");
    await waitFor(() => expect(ipc.pages.s1.body).toBe("# Uno\n\nalpha, unsaved\n"));
    await waitFor(() => expect(draftOf(stepKey("one", "s1"))).toBeUndefined());
  });
});

describe("the drafts of an erased task", () => {
  it("go with those of its steps, and no other task's", () => {
    const other = stepKey("one2", "s1");
    for (const key of [...KEYS, other]) keepDraft(key, { words: "w", base: "" });

    taskDraftsGo("one");

    expect(KEYS.map(draftOf)).toEqual([undefined, undefined, undefined]);
    expect(draftOf(other)).toBeDefined();
    letDraftGo(other);
  });
});
