import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import diary from "../../../fixtures/officials/diary/manifest.json";
import ideas from "../../../fixtures/officials/ideas/manifest.json";
import { every } from "../examples";
import { t } from "../locales";
import Quick from "../Quick";
import { WINKS_ONCE_IN } from "../wink";

const opens = ({ id, name, contributes }: typeof ideas | typeof diary) => ({
  plugin: id,
  name,
  official: true,
  open: true,
  captures: contributes.captures,
  locales: {},
});

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  left: null as string | null,
  waits: Promise.resolve(),
}));

const win = vi.hoisted(() => ({
  hidden: 0,
  focus: null as ((state: { payload: boolean }) => void) | null,
  emitted: [] as string[],
  heard: {} as Record<string, (event: { payload: unknown }) => void>,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => {
    ipc.calls.push({ cmd, args: args ?? {} });
    switch (cmd) {
      case "snapshot":
        return Promise.resolve({
          tasks: [],
          lists: [],
          tags: [],
          counts: {},
          locale: "en",
        });
      case "read":
        return Promise.resolve({
          title: String(args?.text ?? ""),
          tags: [],
          spans: [],
          offers: [],
        });
      case "capture_left":
        return ipc.waits.then(() => ipc.left);
      case "capture_let_go":
        ipc.left = null;
        return Promise.resolve(null);
      case "plugin_captures":
        return Promise.resolve([opens(diary), opens(ideas)]);
      case "quick_asked":
        return Promise.resolve({ door: "task", priority: null });
      case "shortcut":
        return Promise.resolve("Ctrl+Shift+Space");
      case "capture":
        return Promise.resolve({
          id: "01T",
          title: String(args?.text ?? "milk"),
          status: "open",
          order: "a0",
          steps: [],
          journal: [],
          tags: [],
          created: "2026-08-10T10:00:00Z",
        });
      default:
        return Promise.resolve(null);
    }
  },
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    label: "quick",
    hide: () => {
      win.hidden += 1;
      return Promise.resolve();
    },
    isVisible: () => Promise.resolve(win.hidden === 0),
    onFocusChanged: (fn: (state: { payload: boolean }) => void) => {
      win.focus = fn;
      return Promise.resolve(() => {});
    },
  }),
}));

vi.mock("@tauri-apps/api/event", () => ({
  emit: (name: string) => {
    win.emitted.push(name);
    return Promise.resolve();
  },
  listen: (name: string, fn: (event: { payload: unknown }) => void) => {
    win.heard[name] = fn;
    return Promise.resolve(() => {});
  },
}));

beforeEach(() => {
  ipc.calls = [];
  win.hidden = 0;
  win.focus = null;
  win.emitted = [];
  localStorage.clear();
});

const sent = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);
const modes = () => screen.getAllByRole("button").filter((one) => one.hasAttribute("aria-pressed"));
const tabTo = async (name: string) => {
  await screen.findByRole("button", { name });
  for (const _ of modes()) {
    if (screen.queryByRole("button", { name, pressed: true })) return;
    await userEvent.keyboard("{Tab}");
  }
  expect(screen.getByRole("button", { name, pressed: true })).toBeTruthy();
};

describe("capturing without the window", () => {
  it("files what was typed and tells the main window", async () => {
    render(<Quick />);
    const field = await screen.findByRole("textbox");

    await userEvent.type(field, "buy milk{Enter}");

    await waitFor(() => expect(sent("capture").length).toBe(1));
    expect(win.emitted).toContain("captured");
    expect(await screen.findByText(/buy milk/)).toBeTruthy();
  });

  it("goes away when it loses the focus", async () => {
    render(<Quick />);
    await screen.findByRole("textbox");
    win.hidden = 0;

    win.focus?.({ payload: false });

    await waitFor(() => expect(win.hidden).toBeGreaterThan(0));
  });

  it("goes away on Escape", async () => {
    render(<Quick />);
    await screen.findByRole("textbox");
    win.hidden = 0;

    await userEvent.keyboard("{Escape}");

    await waitFor(() => expect(win.hidden).toBeGreaterThan(0));
  });

  it("reads again every time it comes back", async () => {
    render(<Quick />);
    await screen.findByRole("textbox");
    expect(sent("snapshot").length).toBe(1);

    win.focus?.({ payload: true });

    await waitFor(() => expect(sent("snapshot").length).toBe(2));
  });

  it("spends its height on the sentence, and its shortcut sits in the row of modes", async () => {
    render(<Quick />);
    await screen.findByRole("textbox");

    expect(screen.queryByText(/Esc/)).toBeNull();
    const keys = await screen.findByText("Ctrl+Shift+Space");
    expect(keys.parentElement).toBe(screen.getByRole("button", { name: "Task" }).parentElement);
  });

  it("winks instead of giving an example when its turn in the hundred comes", async () => {
    localStorage.setItem("tisty.wink", JSON.stringify({ seen: 0, at: 1 }));
    render(<Quick />);
    await screen.findByRole("textbox");

    act(() => win.focus?.({ payload: true }));

    await waitFor(() =>
      expect(screen.getByRole("textbox").getAttribute("placeholder")).toBe(t("taskWink")),
    );
  });

  it("spends no turn of the hundred while it is only made, hidden, at start", async () => {
    localStorage.setItem("tisty.wink", JSON.stringify({ seen: 0, at: 1 }));
    render(<Quick />);
    await screen.findByRole("textbox");

    expect(JSON.parse(localStorage.getItem("tisty.wink") ?? "{}").seen).toBe(0);
  });

  it("invites a task with one of its examples each time it opens off the wink's turn", async () => {
    localStorage.setItem("tisty.wink", JSON.stringify({ seen: 0, at: WINKS_ONCE_IN }));
    render(<Quick />);
    await screen.findByRole("textbox");

    act(() => win.focus?.({ payload: true }));

    await waitFor(() =>
      expect(every()).toContain(screen.getByRole("textbox").getAttribute("placeholder")),
    );
  });

  it("holds an idea to 140 characters, a task to none", async () => {
    render(<Quick />);
    const task = await screen.findByRole("textbox");
    expect(task.getAttribute("maxlength")).toBeNull();

    await tabTo("Idea");

    expect(screen.getByRole("textbox").getAttribute("maxlength")).toBe("140");
  });

  it("hands a loose idea to Ideas instead of filing a task, after Tab", async () => {
    render(<Quick />);
    await screen.findByRole("textbox");

    await tabTo("Idea");
    await userEvent.type(screen.getByRole("textbox"), "call the vet{Enter}");

    await waitFor(() => expect(sent("plugin_capture").length).toBe(1));
    expect(sent("plugin_capture")[0].args).toEqual({
      plugin: "ideas",
      mode: "idea",
      text: "call the vet",
    });
    expect(sent("capture")).toEqual([]);
    expect(await screen.findByText(/call the vet/)).toBeTruthy();
  });

  it("hands the day to the Diary after Tab, without holding it to an idea's length", async () => {
    render(<Quick />);
    await screen.findByRole("textbox");

    await tabTo("Diary");
    const field = screen.getByRole("textbox");
    expect(field.getAttribute("maxlength")).toBeNull();
    await userEvent.type(field, "walked Rina by the hill{Enter}");

    await waitFor(() => expect(sent("plugin_capture").length).toBe(1));
    expect(sent("plugin_capture")[0].args).toMatchObject({
      plugin: "diary",
      text: "walked Rina by the hill",
    });
    expect(sent("capture")).toEqual([]);
    expect(await screen.findByText(/walked Rina by the hill/)).toBeTruthy();
  });

  it("goes to the last mode on Shift+Tab, and Tab comes round to a task", async () => {
    render(<Quick />);
    await screen.findByRole("textbox");
    await screen.findByRole("button", { name: "Idea" });

    await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
    expect(modes()[modes().length - 1]?.getAttribute("aria-pressed")).toBe("true");
    await userEvent.keyboard("{Tab}");
    await userEvent.type(screen.getByRole("textbox"), "buy milk{Enter}");

    await waitFor(() => expect(sent("capture").length).toBe(1));
    expect(sent("plugin_capture")).toEqual([]);
  });

  it("opens ready for an idea from the idea shortcut, and the same shortcut again closes it", async () => {
    render(<Quick />);
    await screen.findByRole("textbox");

    act(() => win.heard.door?.({ payload: { door: "plugin:ideas/idea", again: false } }));
    expect(await screen.findByRole("button", { name: "Idea", pressed: true })).toBeTruthy();
    win.hidden = 0;

    act(() => win.heard.door?.({ payload: { door: "plugin:ideas/idea", again: true } }));
    await waitFor(() => expect(win.hidden).toBeGreaterThan(0));
  });

  it("switches to a task, without closing, when the task shortcut comes while an idea is open", async () => {
    render(<Quick />);
    await screen.findByRole("textbox");
    act(() => win.heard.door?.({ payload: { door: "plugin:ideas/idea", again: false } }));
    await screen.findByRole("button", { name: "Idea", pressed: true });
    win.hidden = 0;

    act(() => win.heard.door?.({ payload: { door: "task", again: true } }));

    expect(await screen.findByRole("button", { name: "Task", pressed: true })).toBeTruthy();
    expect(win.hidden).toBe(0);
  });
});

describe("a capture that Tisty could not save as it left", () => {
  beforeEach(() => {
    ipc.left = "pay the light tomorrow";
    ipc.waits = Promise.resolve();
  });

  it("is back in the field with the words that say so, and goes once it is sent", async () => {
    render(<Quick />);
    const field = (await screen.findByDisplayValue("pay the light tomorrow")) as HTMLInputElement;
    expect(screen.getByText(t("captureHeld"))).toBeTruthy();

    await userEvent.type(field, "{Enter}");

    await waitFor(() => expect(ipc.left).toBeNull());
    const sent = ipc.calls.filter((one) => one.cmd === "capture");
    expect(sent[0]?.args.text).toBe("pay the light tomorrow");
  });

  it("goes too when the person empties the field, which keeps the keys", async () => {
    render(<Quick />);
    const field = (await screen.findByDisplayValue("pay the light tomorrow")) as HTMLInputElement;

    await userEvent.clear(field);

    await waitFor(() => expect(ipc.left).toBeNull());
    expect(screen.queryByText(t("captureHeld"))).toBeNull();
    expect(field.isConnected).toBe(true);
    expect(ipc.calls.filter((one) => one.cmd === "capture")).toHaveLength(0);
  });

  it("does not take the place of what is being written, and waits for an empty field", async () => {
    let tell = () => {};
    ipc.waits = new Promise<void>((done) => {
      tell = done;
    });
    render(<Quick />);
    const field = (await screen.findByRole("textbox")) as HTMLInputElement;
    await userEvent.type(field, "buy bread");
    tell();
    await waitFor(() => expect(ipc.calls.some((one) => one.cmd === "capture_left")).toBe(true));
    await act(async () => {});

    expect(screen.getByDisplayValue("buy bread")).toBeTruthy();
    expect(screen.queryByText(t("captureHeld"))).toBeNull();
    expect(ipc.left).toBe("pay the light tomorrow");
  });

  it("is still kept after going to another mode and back", async () => {
    render(<Quick />);
    await screen.findByDisplayValue("pay the light tomorrow");

    await userEvent.keyboard("{Tab}");
    await userEvent.keyboard("{Shift>}{Tab}{/Shift}");

    expect(await screen.findByDisplayValue("pay the light tomorrow")).toBeTruthy();
    expect(ipc.left).toBe("pay the light tomorrow");
  });

  it("starts the field over once Tisty has filed what it still shows", async () => {
    ipc.left = null;
    render(<Quick />);
    const field = (await screen.findByRole("textbox")) as HTMLInputElement;
    await userEvent.type(field, "call Ana");

    await act(async () => win.heard.captureFiled?.({ payload: "something else" }));
    expect(screen.getByDisplayValue("call Ana")).toBeTruthy();
    await act(async () => win.heard.captureFiled?.({ payload: "call Ana" }));

    expect(screen.queryByDisplayValue("call Ana")).toBeNull();
  });
});
