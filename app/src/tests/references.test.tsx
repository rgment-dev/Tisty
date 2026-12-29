import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PartReferences, References as Pointing, Reference, Task } from "../core";
import { notesOn } from "../layered";
import { fill, perCount, t } from "../locales";
import { useReferences } from "../pointing";
import { kindCount } from "../refKinds";
import { plainly } from "../refusal";
import { rowOf } from "../rows";
import Detail from "../ui/Detail";
import History, { JournalLink } from "../ui/History";
import { TaskLog } from "../ui/LayerHistory";
import { Finished } from "../ui/LayerMother";
import LayerPages, { MOTHER } from "../ui/LayerPages";
import Parts from "../ui/Parts";
import References from "../ui/References";
import { glyph, phrase } from "../ui/trailWords";

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  answers: {} as Record<string, unknown>,
  refused: {} as Record<string, string>,
  clipboard: [] as string[],
}));

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => path,
  invoke: (cmd: string, args: Record<string, unknown> = {}) => {
    ipc.calls.push({ cmd, args });
    if (ipc.refused[cmd]) return Promise.reject({ code: ipc.refused[cmd] });
    const answer = ipc.answers[cmd];
    return Promise.resolve(typeof answer === "function" ? answer(args) : (answer ?? null));
  },
}));

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
  writeText: async (text: string) => void ipc.clipboard.push(text),
  writeHtml: async () => {},
  readText: async () => "",
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: () => Promise.resolve(() => {}),
  emit: () => Promise.resolve(),
}));
vi.mock("../ui/Sheet", () => ({ default: () => null }));

const UUID = "0f8e2c1a-1111-4222-8333-944455556666";
const LINE = `claude --resume ${UUID}`;

const task = (more: Partial<Task> = {}): Task =>
  ({
    id: "01T",
    title: "report",
    status: "open",
    steps: [
      { id: "s1", text: "measure", order: "a0" },
      { id: "s2", text: "send", order: "a1" },
    ],
    ...more,
  }) as unknown as Task;

const ref = (id: string, more: Partial<Reference> = {}): Reference => ({
  id,
  from: "reference",
  kind: "web",
  target: `https://x.test/${id}`,
  ...more,
});

const pr = ref("pr", { kind: "pr", title: "Fix login", target: "https://x.test/o/r/pull/9" });
const doc = ref("doc", { kind: "doc", title: "Signing notes", target: "tisty:doc/notes.md" });
const other = ref("task", { kind: "task", title: "Review", target: "tisty:task/01U#top" });
const file = ref("file", { kind: "file", target: "attachments/ab/my%20note.png", bytes: 12 });
const resumed = ref("session", {
  kind: "session",
  target: undefined,
  session: UUID,
  agent: "claude-code",
  resume: { line: LINE, in_its_folder: false },
});

const holds = (own: Reference[], parts: PartReferences[] = []): Pointing => ({
  own,
  parts,
  agents: { "claude-code": "Claude Code", codex: "Codex" },
});

interface Shown {
  of?: Task;
  step?: string;
  whole?: { id: string; title: string };
}

const onDoc = vi.fn();
const onTask = vi.fn();
const onError = vi.fn();

const OPEN = task();

function Asked({ of = OPEN, step, whole }: Readonly<Shown>) {
  const { found, again } = useReferences(of, 0, onError);
  return (
    <References
      task={of}
      step={step}
      whole={whole}
      found={found}
      onAgain={again}
      onDoc={onDoc}
      onTask={onTask}
      onError={onError}
    />
  );
}

const shown = async (own: Reference[], more: Shown = {}) => {
  ipc.answers.task_references = holds(own);
  const drawn = render(<Asked {...more} />);
  await screen.findByRole("region", { name: t("left") });
  return drawn;
};

const sent = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd).map((one) => one.args);
const rows = () => screen.queryAllByRole("listitem");
const rowNamed = (name: string) =>
  screen.getByRole("button", { name: fill("referOf", name) }).parentElement as HTMLElement;
const open = (name: string) => userEvent.click(within(rowNamed(name)).getAllByRole("button")[0]);
const menuOf = (name: string) =>
  userEvent.click(screen.getByRole("button", { name: fill("referOf", name) }));
const pick = (name: string) => userEvent.click(screen.getByRole("menuitem", { name }));
const choices = () => screen.queryAllByRole("menuitem").map((one) => one.textContent);
const addButton = () => screen.queryByRole("button", { name: `+ ${t("referAdd")}` });
const startAdding = () => userEvent.click(addButton() as HTMLElement);
const field = () => screen.getByRole("combobox", { name: t("referField") });
const save = () => screen.getByRole("button", { name: t("referSave") }) as HTMLButtonElement;
const paste = (on: Element, text: string) =>
  fireEvent.paste(on, { clipboardData: { getData: () => text } });

beforeEach(() => {
  ipc.calls = [];
  ipc.answers = {
    task_reference_read: { kind: "web" },
    task_reference_put: {},
    task_reference_change: {},
    docs: { docs: [], folders: [] },
    search: { tasks: [] },
  };
  ipc.refused = {};
  ipc.clipboard = [];
  vi.clearAllMocks();
});

afterEach(cleanup);

describe("the list of references", () => {
  it("names each one with the word of its kind and a few words beside it", async () => {
    await shown([
      pr,
      ref("sha", { kind: "commit", target: undefined, commit: "abcdef0123", title: "Cut" }),
      ref("br", { kind: "branch", target: undefined, branch: "feat/x" }),
      resumed,
      file,
    ]);

    expect(rows()).toHaveLength(5);
    for (const [name, kind, detail] of [
      ["Fix login", "refKindPr", "#9"],
      ["Cut", "refKindCommit", "abcdef0"],
      ["feat/x", "refKindBranch", ""],
      [t("refKindSession"), "refKindSession", "Claude Code"],
      ["my%20note.png", "refKindFile", "12"],
    ] as const) {
      const row = within(rowNamed(name));
      expect(row.getByRole("img", { name: t(kind) }), name).toBeTruthy();
      expect(row.getByText(name), name).toBeTruthy();
      expect(rowNamed(name).textContent, name).toContain(detail);
    }
  });

  it("says which step holds one, and on which computer a session is", async () => {
    await shown([
      ref("one", { step: "s2" }),
      ref("far", { kind: "session", target: undefined, agent: "codex", elsewhere: "laptop" }),
    ]);

    expect(rowNamed("x.test/one").textContent).toContain(fill("layerStepN", "2"));
    expect(rowNamed(t("refKindSession")).textContent).toContain("Codex · laptop");
  });

  it("opens a document by its id, a task by its id, a link outside and a file in its folder", async () => {
    await shown([pr, doc, other, file]);

    await open("Signing notes");
    await open("Review");
    await open("Fix login");
    await open("my%20note.png");

    expect(onDoc).toHaveBeenCalledWith("notes.md");
    expect(onTask).toHaveBeenCalledWith("01U");
    expect(sent("open_link")).toEqual([{ url: pr.target }]);
    expect(sent("revealed")).toEqual([{ path: "attachments/ab/my note.png" }]);
  });

  it("leaves inert what is gone and what leads nowhere", async () => {
    await shown([
      { ...doc, gone: true },
      { ...file, gone: true },
      ref("br", { kind: "branch", target: undefined, branch: "feat/x" }),
    ]);

    for (const name of ["Signing notes", "my%20note.png", "feat/x"]) {
      const button = within(rowNamed(name)).getAllByRole("button")[0];
      expect(button.getAttribute("aria-disabled"), name).toBe("true");
      await userEvent.click(button);
    }
    expect(rowNamed("Signing notes").textContent).toContain(t("leftGone"));
    expect(onDoc).not.toHaveBeenCalled();
    expect(sent("revealed")).toEqual([]);
  });

  it("of a step lists only what that step holds and adds there", async () => {
    await shown([ref("mine", { step: "s2" }), ref("loose"), ref("else", { step: "s1" })], {
      step: "s2",
    });

    expect(rows()).toHaveLength(1);
    expect(screen.getByText("x.test/mine")).toBeTruthy();
    expect(screen.getByText(fill("layerStepN", "2"))).toBeTruthy();

    await startAdding();
    await userEvent.type(field(), "https://x.test/new");
    await waitFor(() => expect(save().disabled).toBe(false));
    await userEvent.click(save());

    expect(sent("task_reference_put")).toEqual([
      { id: "01T", step: "s2", typed: { text: "https://x.test/new" } },
    ]);
  });

  it("offers no adding nor changing on a dropped task", async () => {
    await shown([pr], { of: task({ status: "dropped" }) });

    expect(addButton()).toBeNull();
    await menuOf("Fix login");
    expect(choices()).toEqual([t("referCopy")]);
  });

  it("draws nothing for a dropped task that holds none", async () => {
    ipc.answers.task_references = holds([]);
    const { container } = render(<Asked of={task({ status: "dropped" })} />);
    await waitFor(() => expect(sent("task_references")).toHaveLength(1));

    expect(container.textContent).toBe("");
  });
});

describe("adding a reference", () => {
  it("reads a pasted link, shows its kind, takes a title and asks for the list again", async () => {
    ipc.answers.task_reference_read = { kind: "pr", title: "o/r#9" };
    await shown([]);
    await startAdding();
    expect(save().disabled).toBe(true);

    await userEvent.type(field(), "https://x.test/o/r/pull/9");
    await screen.findByRole("button", { name: `${t("referKinds")}: ${t("refKindPr")}` });
    await userEvent.type(screen.getByRole("textbox", { name: t("referTitle") }), "Login");
    await userEvent.click(save());

    expect(sent("task_reference_put")).toEqual([
      { id: "01T", typed: { text: "https://x.test/o/r/pull/9", title: "Login" } },
    ]);
    await waitFor(() => expect(sent("task_references").length).toBeGreaterThan(1));
    expect(screen.queryByRole("combobox")).toBeNull();
  });

  it("offers the common kinds and sends the one that was chosen", async () => {
    ipc.answers.task_reference_read = { kind: "ticket" };
    await shown([]);
    await startAdding();

    await userEvent.click(screen.getByRole("button", { name: t("refKindTicket") }));
    expect(screen.getByPlaceholderText(t("referPasteTicket"))).toBeTruthy();
    await userEvent.type(field(), "ABC-123");
    await waitFor(() => expect(save().disabled).toBe(false));
    await userEvent.click(save());

    expect(sent("task_reference_put")).toEqual([
      { id: "01T", typed: { text: "ABC-123", kind: "ticket" } },
    ]);
  });

  it("asks which agent a typed session id belongs to, among those that are named", async () => {
    ipc.answers.task_reference_read = { kind: "session" };
    await shown([]);
    await startAdding();

    await userEvent.click(screen.getByRole("button", { name: t("refKindSession") }));
    const agents = screen.getByRole("combobox", { name: t("referAgent") });
    expect(
      within(agents)
        .getAllByRole("option")
        .map((one) => one.textContent),
    ).toEqual(["Claude Code", "Codex"]);
    await userEvent.selectOptions(agents, "codex");
    await userEvent.type(field(), UUID);
    await waitFor(() => expect(save().disabled).toBe(false));
    await userEvent.click(save());

    expect(sent("task_reference_put")).toEqual([
      { id: "01T", typed: { text: UUID, kind: "session", agent: "codex" } },
    ]);
  });

  it("looks for documents and tasks by words and adds the one picked", async () => {
    ipc.answers.task_reference_read = { kind: "other", refused: "referNotALink" };
    ipc.answers.docs = {
      docs: [{ id: "d1", file: "plan.md", title: "Watering plan", order: "a" }],
      folders: [],
    };
    ipc.answers.search = {
      tasks: [
        { id: "01T", title: "watering itself", status: "open" },
        { id: "01U", title: "watering pump", status: "open" },
      ],
    };
    await shown([]);
    await startAdding();

    await userEvent.type(field(), "watering");

    expect(await screen.findByRole("option", { name: /Watering plan/ })).toBeTruthy();
    expect(await screen.findByRole("option", { name: /watering pump/ })).toBeTruthy();
    expect(screen.queryByRole("option", { name: /watering itself/ })).toBeNull();
    expect(screen.queryByRole("button", { name: t("referSave") })).toBeNull();

    await userEvent.click(screen.getByRole("option", { name: /Watering plan/ }));

    expect(sent("task_reference_put")).toEqual([
      { id: "01T", typed: { text: "tisty:doc/plan.md" } },
    ]);
  });

  it("says why it was refused and keeps the words", async () => {
    ipc.answers.task_reference_read = { kind: "other", refused: "referAPath" };
    await shown([]);
    await startAdding();

    await userEvent.type(field(), "/home/x");

    expect((await screen.findByRole("alert")).textContent).toBe(t("referAPath"));
    expect((field() as HTMLInputElement).value).toBe("/home/x");
    expect(save().disabled).toBe(true);
  });

  it("closes on Escape and adds nothing", async () => {
    await shown([]);
    await startAdding();
    await userEvent.type(field(), "https://x.test/a");

    await userEvent.keyboard("{Escape}");

    expect(screen.queryByRole("combobox")).toBeNull();
    expect(addButton()).toBeTruthy();
    expect(sent("task_reference_put")).toEqual([]);
  });

  it("takes a link pasted on the list at once", async () => {
    await shown([pr]);

    paste(screen.getByRole("region", { name: t("left") }), "  https://x.test/a  ");

    expect(sent("task_reference_put")).toEqual([
      { id: "01T", typed: { text: "https://x.test/a" } },
    ]);
    await waitFor(() => expect(sent("task_references").length).toBeGreaterThan(1));
  });

  it("puts what was pasted and refused in the field", async () => {
    ipc.refused.task_reference_put = "referAlready";
    ipc.answers.task_reference_read = { kind: "web", refused: "referAlready" };
    await shown([pr]);

    paste(screen.getByRole("region", { name: t("left") }), "https://x.test/o/r/pull/9");

    expect((await screen.findByRole("alert")).textContent).toBe(t("referAlready"));
    expect((field() as HTMLInputElement).value).toBe("https://x.test/o/r/pull/9");
  });

  it("takes nothing pasted on a dropped task", async () => {
    await shown([pr], { of: task({ status: "dropped" }) });

    paste(screen.getByRole("region", { name: t("left") }), "https://x.test/a");

    expect(sent("task_reference_put")).toEqual([]);
  });

  it.each([
    ["referKeyCut", { key: "cut" }],
    ["referKeyLeft", { key: "left" }],
    ["referRaised", { raised: true }],
  ] as const)("tells %s once it is kept", async (word, told) => {
    ipc.answers.task_reference_put = told;
    await shown([pr]);

    paste(screen.getByRole("region", { name: t("left") }), "https://x.test/a");

    expect((await screen.findByRole("alert")).textContent).toBe(t(word));
  });
});

describe("the menu of a reference", () => {
  it("removes it", async () => {
    await shown([pr]);

    await menuOf("Fix login");
    await pick(t("referRemove"));

    expect(sent("task_reference_remove")).toEqual([{ id: "01T", reference: "pr" }]);
  });

  it("moves it to another step, to the task or to the whole", async () => {
    await shown([{ ...pr, step: "s1" }], { whole: { id: "01W", title: "move house" } });
    const to = async (name: string) => {
      await menuOf("Fix login");
      await pick(t("referMove"));
      await pick(name);
    };

    await to(t("referMoveTask"));
    await to("move house");
    await to(fill("layerStepNumbered", "2", "send"));

    expect(sent("task_reference_move")).toEqual([
      { id: "01T", reference: "pr", to: "01T" },
      { id: "01T", reference: "pr", to: "01W" },
      { id: "01T", reference: "pr", to: "01T", step: "s2" },
    ]);
  });

  it("changes the title and sends the words only when they changed", async () => {
    await shown([pr]);

    await menuOf("Fix login");
    await pick(t("referChange"));
    expect((field() as HTMLInputElement).value).toBe(pr.target);
    const title = screen.getByRole("textbox", { name: t("referTitle") });
    await userEvent.clear(title);
    await userEvent.click(screen.getByRole("button", { name: t("referChangeSave") }));

    expect(sent("task_reference_change")).toEqual([
      { id: "01T", reference: "pr", typed: { text: "", title: "" } },
    ]);
  });

  it("copies what names it", async () => {
    await shown([pr]);

    await menuOf("Fix login");
    await pick(t("referCopy"));

    expect(ipc.clipboard).toEqual([pr.target]);
  });

  it("offers no move or removal for a link written in the words, and says why", async () => {
    await shown([{ ...pr, from: "link" }]);

    await menuOf("Fix login");

    expect(choices()).toEqual([t("referCopy"), t("referChange")]);
    expect(screen.getByText(t("referInWords"))).toBeTruthy();
  });

  it("puts a changed link from the words as a reference of its own", async () => {
    await shown([{ ...pr, from: "link" }]);

    await menuOf("Fix login");
    await pick(t("referChange"));
    await userEvent.click(screen.getByRole("button", { name: t("referChangeSave") }));

    expect(sent("task_reference_put")).toEqual([
      { id: "01T", typed: { text: pr.target, kind: "pr", title: "Fix login" } },
    ]);
  });
});

describe("taking a session up again", () => {
  it("shows the line, names the agent and copies it", async () => {
    await shown([resumed]);

    await open(t("refKindSession"));

    expect(screen.getByText(LINE)).toBeTruthy();
    expect(screen.getByText(fill("referResumeHow", "Claude Code"))).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: t("referResumeCopy") }));
    expect(ipc.clipboard).toEqual([LINE]);
    expect(await screen.findByRole("button", { name: t("referCopied") })).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: t("referClose") }));
    expect(screen.queryByText(LINE)).toBeNull();
  });

  it("says the folder is needed when the agent finds it only from there", async () => {
    await shown([{ ...resumed, resume: { line: LINE, in_its_folder: true } }]);

    await menuOf(t("refKindSession"));
    await pick(fill("referResume", "Claude Code"));

    expect(screen.getByText(fill("referResumeThere", "Claude Code"))).toBeTruthy();
  });
});

describe("what the parts of a whole point at", () => {
  it("is counted by kind on the row of each part, which opens it", async () => {
    ipc.answers.parts_of = [
      { id: "p1", title: "pack", status: "open" },
      { id: "p2", title: "drive", status: "open" },
    ];
    const onOpen = vi.fn();
    render(
      <Parts
        task={task()}
        whole={{ open: 2, closed: 0 } as never}
        holds={[{ part: "p1", kinds: { web: 2, pr: 1 } }]}
        onOpen={onOpen}
        onComplete={() => {}}
      />,
    );

    const name = await screen.findByRole("button", { name: "pack" });
    const row = name.parentElement as HTMLElement;
    for (const [kind, count] of [
      ["pr", 1],
      ["web", 2],
    ] as const) {
      const image = within(row).getByRole("img", { name: kindCount(kind, count) });
      expect(image.getAttribute("title")).toBe(kindCount(kind, count));
      expect(image.textContent?.trim()).toBe(String(count));
    }
    expect(screen.getAllByRole("img", { name: /web link/ })).toHaveLength(1);

    await userEvent.click(name);
    expect(onOpen).toHaveBeenCalledWith("p1");
  });
});

describe("the documents a finished task left", () => {
  it("are the documents it points at that are still there", async () => {
    ipc.answers.task_references = holds([doc, { ...doc, id: "g", title: "Lost", gone: true }, pr]);
    render(<Finished task={task({ status: "done" })} onGo={() => {}} onDoc={onDoc} />);

    await userEvent.click(await screen.findByRole("button", { name: "Signing notes" }));

    expect(onDoc).toHaveBeenCalledWith("notes.md");
    expect(screen.queryByRole("button", { name: "Lost" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Fix login" })).toBeNull();
  });
});

describe("a note that only carries a reference for older builds", () => {
  const at = "2026-08-01T10:00:00Z";
  const carried = (more: Partial<Task> = {}) =>
    task({
      log: [
        { id: "n1", at, body: "<https://x.test/a>", backing: true },
        { id: "n2", at, body: "called them" },
        { id: "n3", at, body: "<https://x.test/b>", backing: true },
      ] as never,
      volume: { journal: 1 },
      ...more,
    });

  it("is not among the notes of the task", () => {
    expect(notesOn(carried(), null).map((one) => one.id)).toEqual(["n2"]);
  });

  it("is neither counted nor shown in the journal under the page", () => {
    render(
      <>
        <JournalLink task={carried()} />
        <History task={carried()} />
      </>,
    );

    expect(screen.getByText(perCount("journalMany", 1))).toBeTruthy();
    expect(screen.getByText("called them")).toBeTruthy();
    expect(screen.queryByText(/x\.test/)).toBeNull();
  });

  it("is neither counted nor shown on the pages of a layered task", () => {
    render(
      <>
        <LayerPages task={carried()} at={MOTHER} onGo={() => {}} />
        <TaskLog task={carried()} onGo={() => {}} />
      </>,
    );

    const page = screen.getByRole("button", { name: new RegExp(t("layerTaskLog")) });
    expect(page.querySelector("em")?.textContent).toBe("1");
    expect(screen.getByText("called them")).toBeTruthy();
    expect(screen.queryByText(/x\.test/)).toBeNull();
  });

  it("shows the journal count the core gave among the facts of an open task", async () => {
    ipc.answers.task_story = {
      pages: [{ n: 0, at, by: "d", chapter: "marked", text: "x", on: true }],
    };
    const act = () => {};
    render(
      <Detail
        task={carried({ steps: [] })}
        lists={[]}
        known={[]}
        onCollapse={act}
        onPatch={act}
        onComplete={act}
        onDiscard={act}
        onReopen={act}
        onStillOpen={act}
        onErase={act}
        onFold={act}
        onReadAs={act}
        onClose={act}
      />,
    );

    const fact = (await screen.findByText(t("factJournal"))).parentElement as HTMLElement;
    expect(fact.querySelector("dt")?.textContent).toBe("1");
  });

  it("is left off the row", () => {
    const row = rowOf(carried());

    expect(row.log).toBeUndefined();
    expect(row.volume?.journal).toBe(1);
  });
});

describe("references elsewhere in the window", () => {
  it("are left out of a row", () => {
    const row = rowOf(task({ referred: [{}] }));

    expect("referred" in row).toBe(false);
    expect(row.id).toBe("01T");
  });

  it.each([
    ["referred", "↗", "trailReferred"],
    ["rereferred", "↗", "trailRereferred"],
    ["unreferred", "⨯", "trailUnreferred"],
  ] as const)("tell the chapter %s in the trail", (chapter, mark, word) => {
    const page = { n: 0, at: "", by: "d", chapter, kind: "pr", title: "Fix" } as never;

    expect(glyph(page)).toBe(mark);
    expect(phrase(page, () => undefined)).toBe(fill(word, "Fix"));
  });
});

describe("the field a reference is typed in", () => {
  const typing = async (text: string) => {
    await shown([]);
    await startAdding();
    await userEvent.type(field(), text);
  };

  it("draws the figure of every kind in the menu of kinds", async () => {
    await shown([]);
    await startAdding();

    await userEvent.click(screen.getByRole("button", { name: `${t("referMoreKinds")}…` }));

    const items = screen.getAllByRole("menuitem");
    expect(items.length).toBeGreaterThan(5);
    for (const item of items)
      expect(item.querySelector("svg"), item.textContent ?? "").toBeTruthy();
  });

  it("sends on Enter before the dry run has answered", async () => {
    ipc.answers.task_reference_read = () => new Promise(() => {});
    await typing("https://x.test/a");

    await userEvent.keyboard("{Enter}");

    expect(sent("task_reference_put")).toEqual([
      { id: "01T", typed: { text: "https://x.test/a" } },
    ]);
  });

  it("sends nothing on Enter once those very words are refused", async () => {
    ipc.answers.task_reference_read = { kind: "web", refused: "referAlready" };
    await typing("https://x.test/a");
    await screen.findByRole("alert");

    await userEvent.keyboard("{Enter}");

    expect(sent("task_reference_put")).toEqual([]);
  });

  it("looks for nothing when the words read like an address, so Enter picks no old result", async () => {
    ipc.answers.task_reference_read = { kind: "other", refused: "referNotALink" };
    ipc.answers.search = { tasks: [{ id: "01U", title: "ftp pump", status: "open" }] };
    await typing("ftp");
    await screen.findByRole("option", { name: /ftp pump/ });

    await userEvent.type(field(), "://files.test/a");

    expect((await screen.findByRole("alert")).textContent).toBe(t("referNotALink"));
    expect(screen.queryByRole("option")).toBeNull();
    await userEvent.keyboard("{Enter}");
    expect(sent("task_reference_put")).toEqual([]);
  });

  it.each([
    ["a ticket that is only a name", { kind: "ticket" as const, title: "ABC-1" }],
    ["a session", { kind: "session" as const, session: UUID, title: "Fix", branch: "feat/x" }],
  ])("shows only the title when changing %s", async (_, more) => {
    await shown([ref("named", { target: undefined, ...more })]);

    await menuOf(more.title);
    await pick(t("referChange"));

    expect(screen.queryByRole("combobox")).toBeNull();
    expect((screen.getByRole("textbox", { name: t("referTitle") }) as HTMLInputElement).value).toBe(
      more.title,
    );
  });

  it.each([
    ["a session", { kind: "session" as const, session: UUID, title: "Fix" }],
    ["a ticket that is only a name", { kind: "ticket" as const, title: "ABC-1" }],
  ])("focuses the title when changing %s, so Escape closes it", async (_, more) => {
    await shown([ref("named", { target: undefined, ...more })]);
    await menuOf(more.title);
    await pick(t("referChange"));
    const title = screen.getByRole("textbox", { name: t("referTitle") });

    await waitFor(() => expect(document.activeElement).toBe(title));
    await userEvent.keyboard("{Escape}");

    expect(screen.queryByRole("textbox", { name: t("referTitle") })).toBeNull();
  });

  it("changes only kind and title of a link written in the text, and sends its address as it is", async () => {
    await shown([{ ...pr, from: "link" }]);
    await menuOf("Fix login");
    await pick(t("referChange"));

    expect(screen.queryByRole("combobox")).toBeNull();
    const title = screen.getByRole("textbox", { name: t("referTitle") });
    await userEvent.clear(title);
    await userEvent.type(title, "Sign in");
    await userEvent.click(screen.getByRole("button", { name: t("referChangeSave") }));

    expect(sent("task_reference_put")).toEqual([
      { id: "01T", typed: { text: pr.target, kind: "pr", title: "Sign in" } },
    ]);
  });

  it("says the task already has what is added twice", () => {
    expect(plainly({ code: "referAlready" })).toBe("The task already has it");
  });

  it.each([
    ["a document", doc, "Signing notes"],
    ["a task", other, "Review"],
    ["a file", file, "my%20note.png"],
  ])("offers no change for %s of Tisty", async (_, one, name) => {
    await shown([one]);

    await menuOf(name);

    expect(choices()).not.toContain(t("referChange"));
    expect(choices()).toContain(t("referRemove"));
  });
});

describe("an open history", () => {
  it("asks for the story again after a reference is added", async () => {
    ipc.answers.task_references = holds([]);
    ipc.answers.task_story = { pages: [] };
    const act = () => {};
    render(
      <Detail
        task={task({ layered: true, steps: [] } as Partial<Task>)}
        lists={[]}
        known={[]}
        onCollapse={act}
        onPatch={act}
        onComplete={act}
        onDiscard={act}
        onReopen={act}
        onStillOpen={act}
        onErase={act}
        onFold={act}
        onReadAs={act}
        onClose={act}
      />,
    );
    await userEvent.click(
      await screen.findByRole("button", { name: new RegExp(t("layerHistory")) }),
    );
    await waitFor(() => expect(sent("task_story").length).toBeGreaterThan(0));
    const before = sent("task_story").length;

    paste(await screen.findByRole("region", { name: t("left") }), "https://x.test/a");

    await waitFor(() => expect(sent("task_story").length).toBeGreaterThan(before));
  });
});
