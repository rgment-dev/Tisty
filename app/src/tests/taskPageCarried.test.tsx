import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { carrying } from "../carrying";
import type { Task } from "../core";
import { type DeskActs, DeskActsProvider } from "../desk";
import { draftOf, letDraftGo } from "../drafts";
import { useReferences } from "../pointing";
import { cut } from "../saving";
import Detail from "../ui/Detail";
import References from "../ui/References";
import TaskWords from "../ui/TaskWords";

const KEY = "task:one";

type Sheeted = { value: string; onWrite: (text: string) => void };

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  disk: "",
  file: "t_one-0001",
  refuses: null as string | null,
  moved: false,
  clashes: false,
  round: null as (() => Promise<void>) | null,
  sheet: null as Sheeted | null,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
    ipc.calls.push({ cmd, args });
    switch (cmd) {
      case "sync_state":
        return { asked: true, mode: "folder", chosen: "D:/Shared" };
      case "folder_astir":
        return "still";
      case "sync_now":
        await ipc.round?.();
        return { carried: ipc.round ? "both" : "went", undecided: [] };
      case "task_doc_open":
        return { file: ipc.file, body: ipc.disk, held: false };
      case "task_doc_make":
        ipc.file = "t_one-0001";
        ipc.disk = String(args.body);
        return { file: ipc.file, print: "p" };
      case "doc_write":
        if (ipc.refuses) throw { code: ipc.refuses };
        if (ipc.moved) throw { code: "documentMoved", name: ipc.file };
        ipc.disk = String(args.body);
        return { id: ipc.file, title: "", print: "p" };
      case "task_doc_merge":
        if (ipc.clashes && args.prefer !== "mine") return false;
        ipc.moved = false;
        ipc.disk = `${ipc.disk}${String(args.mine)}`;
        return true;
      case "task_reference_read":
        return { kind: "web" };
      case "task_reference_put":
        if (ipc.refuses) throw { code: ipc.refuses };
        return {};
      case "task_references":
        return { own: [], parts: [], agents: {} };
      case "task_step_dates":
        return [];
      default:
        return null;
    }
  },
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: () => Promise.resolve(() => {}),
  emit: () => Promise.resolve(),
}));
vi.mock("../ui/Sheet", () => ({
  default: (props: Sheeted) => {
    ipc.sheet = props;
    return <p data-testid="sheet">{props.value}</p>;
  },
}));

const task = (ticked = 0) =>
  ({
    id: "one",
    title: "Rina's booster",
    status: "open",
    volume: { steps: 1, steps_done: ticked },
  }) as unknown as Task;

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const typing = (words: string) => act(async () => ipc.sheet?.onWrite(words));
const sent = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);
const pushes = () => sent("sync_now").filter((one) => one.args.way === "push");
const shown = () => screen.getByTestId("sheet").textContent;

let carrier: ReturnType<typeof carrying>;
let brought: () => void;

const opened = async (what: (ticked: number) => ReactNode) => {
  const acts = { carries: { current: carrier } } as unknown as DeskActs;
  const drawn = (ticked = 0) => <DeskActsProvider value={acts}>{what(ticked)}</DeskActsProvider>;
  const { rerender } = render(drawn());
  brought = () => rerender(drawn(1));
  await pass(1000);
  ipc.calls = [];
};
const page = (ticked: number) => <TaskWords task={task(ticked)} onError={() => {}} />;

beforeEach(() => {
  vi.useFakeTimers();
  Object.assign(ipc, { calls: [], disk: "one\n", file: "t_one-0001", refuses: null, moved: false });
  ipc.clashes = false;
  ipc.round = null;
  brought = () => {};
  carrier = carrying(() => brought());
});

afterEach(() => {
  cleanup();
  carrier.stop();
  vi.useRealTimers();
  cut(KEY);
  letDraftGo(KEY);
});

describe("the words of a task's page are carried once they are saved", () => {
  it.each([
    ["on a page already made", "t_one-0001", "doc_write"],
    ["as the first words that make it", "", "task_doc_make"],
  ])("%s", async (_, file, cmd) => {
    ipc.file = file;
    await opened(page);

    await typing("one, more\n");
    expect(sent(cmd)).toHaveLength(0);
    await pass(3900);
    expect(sent(cmd)).toHaveLength(1);
    expect(pushes()).toHaveLength(0);

    await pass(60_000);
    expect(pushes()).toHaveLength(1);
  });

  it("with no round while the typing goes on, and one after it", async () => {
    await opened(page);

    for (let key = 0; key < 40; key++) {
      await typing(`one ${"a".repeat(key)}\n`);
      await pass(250);
    }
    expect(sent("doc_write").length).toBeGreaterThan(1);
    expect(pushes()).toHaveLength(0);

    await pass(60_000);
    expect(pushes()).toHaveLength(1);
  });

  it("and not while the disk refuses them", async () => {
    ipc.refuses = "documentLocked";
    await opened(page);

    await typing("one, more\n");
    await pass(60_000);

    expect(sent("doc_write").length).toBeGreaterThan(0);
    expect(pushes()).toHaveLength(0);
  });

  it("once they are woven into what another computer wrote", async () => {
    ipc.moved = true;
    await opened(page);

    await typing("one, more\n");
    await pass(60_000);

    expect(sent("task_doc_merge")).toHaveLength(1);
    expect(pushes()).toHaveLength(1);
  });
});

describe("words that cannot be woven", () => {
  it("are carried only once the person keeps their own", async () => {
    ipc.moved = true;
    ipc.clashes = true;
    await opened(page);

    await typing("one, more\n");
    await pass(60_000);
    expect(pushes()).toHaveLength(0);

    fireEvent.click(screen.getByRole("button", { name: "Save mine anyway" }));
    await pass(60_000);
    expect(pushes()).toHaveLength(1);
  });
});

describe("a round that ends while the person still types on a task's page", () => {
  it("keeps every key typed before, during and after it, on the screen and on the disk", async () => {
    let ends: () => void = () => {};
    ipc.round = () =>
      new Promise((done) => {
        ends = done;
      });
    await opened(page);

    await typing("one a\n");
    await pass(6000);
    expect(pushes()).toHaveLength(1);

    await typing("one a b\n");
    await act(async () => ends());
    expect(shown()).toBe("one a b\n");
    await typing("one a b c\n");
    await pass(3000);

    expect(shown()).toBe("one a b c\n");
    expect(ipc.disk).toBe("one a b c\n");
    expect(draftOf(KEY)).toBeUndefined();
  });

  it("weaves what the round brought with the words, and loses neither", async () => {
    let ends: () => void = () => {};
    ipc.round = () =>
      new Promise((done) => {
        ends = done;
      });
    await opened(page);
    await typing("one a\n");
    await pass(6000);

    await typing("one a b\n");
    ipc.disk = "[x] from afar\n";
    ipc.moved = true;
    await act(async () => ends());
    await pass(3000);

    expect(ipc.disk).toBe("[x] from afar\none a b\n");
    expect(shown()).toBe("[x] from afar\none a b\n");
    expect(draftOf(KEY)).toBeUndefined();
  });
});

const referred = task();

function Referring() {
  const { found, again } = useReferences(referred, 0);
  return <References task={referred} found={found} onAgain={again} onError={() => {}} />;
}

describe("a reference added to a task", () => {
  const refers = async () => {
    await opened(() => <Referring />);
    fireEvent.click(screen.getByRole("button", { name: "+ Add a reference" }));
    fireEvent.change(screen.getByRole("combobox", { name: /paste a link/i }), {
      target: { value: "https://example.org" },
    });
    await pass(500);
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await pass(60_000);
    expect(sent("task_reference_put")).toHaveLength(1);
  };

  it("is carried once", async () => {
    await refers();
    expect(pushes()).toHaveLength(1);
  });

  it("is not carried when it is refused", async () => {
    ipc.refuses = "referNotALink";
    await refers();
    expect(pushes()).toHaveLength(0);
  });
});

describe("the references of a task", () => {
  it("are asked again once the words of its page are saved", async () => {
    const act = vi.fn();
    const detail = (ticked: number) => (
      <Detail
        task={task(ticked)}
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
      />
    );
    await opened(detail);

    await typing("one <https://gl.example/page>\n");
    await pass(10_000);

    expect(sent("doc_write")).toHaveLength(1);
    const asked = ipc.calls.findIndex((one) => one.cmd === "task_references");
    expect(asked).toBeGreaterThan(ipc.calls.findIndex((one) => one.cmd === "doc_write"));
  });
});
