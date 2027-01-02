import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fill, t } from "../locales";
import { unkept } from "../plugins/kept/captures";
import Quick from "../Quick";
import { said } from "../quadrants";

interface Waiting {
  resolve: () => void;
  reject: (why: unknown) => void;
  stored: string | null;
}

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  locale: "en",
  modes: [] as unknown[] | Promise<unknown[]> | "fail",
  // What `plugin_capture` does: answer at once, or wait to be settled by hand.
  capture: "ok" as "ok" | "wait" | { rejects: unknown },
  waiting: [] as Waiting[],
  // The modes once the main window tried to have a plugin back.
  back: null as unknown[] | null,
  // Whether the words held are already where the plugin writes.
  written: false as boolean | "fail",
  // What the window was last opened for, what it takes to know, or no answer.
  asked: "task" as string | null | Promise<string> | "fail",
  priority: null as string | null,
  // The keys each door holds: none for the doors left out.
  keys: {} as Record<string, string | Promise<string>>,
}));

const win = vi.hoisted(() => ({
  hidden: 0,
  // Whether it is still in sight once told to hide.
  stays: false,
  told: [] as unknown[][],
  focus: null as ((state: { payload: boolean }) => void) | null,
  heard: {} as Record<string, (event: { payload: unknown }) => void>,
  // The event nobody can be told of.
  deaf: null as string | null,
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
          locale: ipc.locale,
        });
      case "plugin_captures":
        return ipc.modes === "fail" ? Promise.reject(new Error("no")) : Promise.resolve(ipc.modes);
      case "plugin_capture": {
        if (ipc.capture === "ok") return Promise.resolve(null);
        if (typeof ipc.capture === "object") return Promise.reject(ipc.capture.rejects);
        return new Promise<null>((resolve, reject) => {
          ipc.waiting.push({
            resolve: () => resolve(null),
            reject,
            stored: localStorage.getItem("tisty.captures"),
          });
        });
      }
      case "plugin_capture_written":
        return ipc.written === "fail"
          ? Promise.reject(new Error("no"))
          : Promise.resolve(ipc.written);
      case "quick_asked": {
        const { asked, priority } = ipc;
        if (asked === "fail") return Promise.reject(new Error("no"));
        return Promise.resolve(asked).then((door) => door && { door, priority });
      }
      case "shortcut":
        return Promise.resolve(ipc.keys[String(args?.door)] ?? null);
      case "read":
        return Promise.resolve({
          title: String(args?.text ?? ""),
          tags: [],
          spans: [],
          offers: [],
        });
      default:
        return Promise.resolve(null);
    }
  },
}));

const clipboard = vi.hoisted(() => [] as string[]);

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
  writeText: async (text: string) => void clipboard.push(text),
  writeHtml: async () => undefined,
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    label: "quick",
    hide: () => {
      win.hidden += 1;
      return Promise.resolve();
    },
    isVisible: () => Promise.resolve(win.stays || win.hidden === 0),
    onFocusChanged: (fn: (state: { payload: boolean }) => void) => {
      win.focus = fn;
      return Promise.resolve(() => {});
    },
  }),
}));

vi.mock("@tauri-apps/api/event", () => ({
  emit: (...said: unknown[]) => {
    win.told.push(said);
    if (said[0] === "pluginWanted") {
      if (ipc.back) ipc.modes = ipc.back;
      queueMicrotask(() => win.heard.pluginTried?.({ payload: said[1] }));
    }
    return Promise.resolve();
  },
  listen: (name: string, hear: (event: { payload: unknown }) => void) => {
    if (name === win.deaf) return Promise.reject(new Error("no"));
    win.heard[name] = hear;
    return Promise.resolve(() => {});
  },
}));

const note = { id: "note", title: "Jot", icon: "pencil", hint: "Say it", to: "the notebook" };
const page = { id: "day", title: "Diary", icon: "leaf", hint: "A page", to: "the diary" };

const community = (over: Record<string, unknown> = {}) => ({
  plugin: "notebook",
  name: "Notebook",
  official: false,
  open: true,
  captures: [note],
  locales: {},
  ...over,
});
const official = () => ({
  plugin: "diary",
  name: "Diario",
  official: true,
  open: true,
  captures: [page],
  locales: {},
});

beforeEach(() => {
  ipc.calls = [];
  ipc.locale = "en";
  ipc.modes = [official(), community()];
  ipc.capture = "ok";
  ipc.waiting = [];
  ipc.back = null;
  ipc.written = false;
  ipc.asked = "task";
  ipc.priority = null;
  ipc.keys = { task: "Ctrl+Shift+Space" };
  clipboard.length = 0;
  win.hidden = 0;
  win.stays = false;
  win.deaf = null;
  win.told = [];
  win.focus = null;
  win.heard = {};
  localStorage.clear();
  unkept.put({});
});

const sent = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);
const pressed = () =>
  screen
    .getAllByRole("button")
    .filter((one) => one.getAttribute("aria-pressed") === "true")
    .map((one) => one.textContent);
const names = () =>
  screen
    .getAllByRole("button")
    .filter((one) => one.hasAttribute("aria-pressed"))
    .map((one) => one.textContent);
// The one that waits only holds what is typed until it is known what for.
const fields = () =>
  screen.queryAllByRole("textbox").filter((one) => one.ariaLabel !== t("viewOpening"));
const jotMode = () => screen.findByRole("button", { name: "Jot" });
const heldNow = () => JSON.parse(localStorage.getItem("tisty.captures") ?? "{}");

// Opens the capture on the plugin's mode, with the field ready.
async function inJot() {
  render(<Quick />);
  await screen.findByRole("textbox");
  await userEvent.click(await jotMode());
  return screen.findByRole("textbox", { name: "Say it" });
}

describe("the modes plugins add to the quick capture", () => {
  it("come after Task in the order given, and Tab goes through them and comes round", async () => {
    render(<Quick />);
    await screen.findByRole("textbox");
    await jotMode();

    expect(names()).toEqual(["Task", "Diary", "Jot"]);
    expect(pressed()).toEqual(["Task"]);
    for (const next of ["Diary", "Jot", "Task"]) {
      await userEvent.keyboard("{Tab}");
      expect(pressed()).toEqual([next]);
    }
    await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
    expect(pressed()).toEqual(["Jot"]);
  });

  it("are said in the spoken language, then in English, then in the manifest's words", async () => {
    ipc.locale = "es";
    ipc.modes = [
      community({
        locales: {
          es: { name: "Cuaderno", captures: { note: { title: "Anotar", to: "el cuaderno" } } },
          en: { captures: { note: { title: "Jot in english", hint: "In English" } } },
        },
      }),
    ];

    render(<Quick />);

    const mode = await screen.findByRole("button", { name: "Anotar" });
    await userEvent.click(mode);
    // The hint was not translated to Spanish, so English's comes before the manifest's.
    expect(await screen.findByRole("textbox", { name: "In English" })).toBeTruthy();
    expect(screen.getByText("Cuaderno · el cuaderno")).toBeTruthy();
  });

  it("show a community plugin's name and where the words go, and a Tisty one none", async () => {
    render(<Quick />);
    await userEvent.click(await jotMode());
    expect(screen.getByText("Notebook · the notebook")).toBeTruthy();

    await userEvent.click(screen.getByRole("button", { name: "Diary" }));

    expect(screen.queryByText(/Diario/)).toBeNull();
    expect(screen.queryByText(/the diary/)).toBeNull();
    expect(screen.queryByText(/Notebook ·/)).toBeNull();
  });

  it("wear in the field the line their plugin draws by itself", async () => {
    ipc.modes = [community({ captures: [{ ...note, icon: "path:M3 3h18v18" }] })];
    await inJot();
    expect(document.querySelector('svg.glyph path[d="M3 3h18v18"]')).toBeTruthy();
  });

  it("are only Task when no plugin adds one", async () => {
    ipc.modes = [];

    render(<Quick />);
    await screen.findByRole("textbox");

    await waitFor(() => expect(sent("plugin_captures").length).toBe(1));
    expect(names()).toEqual(["Task"]);
  });

  it("are only Task when the plugins cannot be asked", async () => {
    ipc.modes = "fail";

    render(<Quick />);
    await screen.findByRole("textbox");

    await waitFor(() => expect(sent("plugin_captures").length).toBe(1));
    expect(names()).toEqual(["Task"]);
  });
});

describe("keeping words in a plugin's mode", () => {
  it("says the plugin is coming when its mode is chosen", async () => {
    render(<Quick />);
    await screen.findByRole("textbox");
    await jotMode();
    const coming = () => win.told.filter(([word]) => word === "capturing");

    expect(coming()).toEqual([]);
    await userEvent.keyboard("{Tab}{Tab}");
    expect(coming().map(([, plugin]) => plugin)).toEqual(["diary", "notebook"]);

    ipc.asked = "plugin:notebook/note";
    act(() => win.focus?.({ payload: false }));
    await act(async () => win.focus?.({ payload: true }));
    await waitFor(() => expect(coming()).toHaveLength(3));
  });

  it("hands them to that plugin and shows them kept", async () => {
    const field = await inJot();

    await userEvent.type(field, "remember the milk{Enter}");

    await waitFor(() => expect(sent("plugin_capture").length).toBe(1));
    expect(sent("plugin_capture")[0].args).toEqual({
      plugin: "notebook",
      mode: "note",
      text: "remember the milk",
    });
    expect(await screen.findByText("✓")).toBeTruthy();
    expect(screen.getByText(/remember the milk/)).toBeTruthy();
    expect(sent("capture")).toEqual([]);
  });

  it("holds the words on this computer before the call, and lets them go once it answers", async () => {
    ipc.capture = "wait";
    const field = await inJot();

    await userEvent.type(field, "mine{Enter}");
    await waitFor(() => expect(ipc.waiting.length).toBe(1));

    expect(JSON.parse(ipc.waiting[0].stored ?? "{}")["plugin:notebook/note"].text).toBe("mine");
    expect(heldNow()["plugin:notebook/note"].text).toBe("mine");
    await act(async () => ipc.waiting[0].resolve());

    expect(await screen.findByText("✓")).toBeTruthy();
    expect(heldNow()).toEqual({});
  });

  it("shows them as on their way while the plugin has not answered", async () => {
    ipc.capture = "wait";
    const field = await inJot();

    await userEvent.type(field, "on its way{Enter}");

    expect(await screen.findByText("…")).toBeTruthy();
    expect(screen.getByText("on its way")).toBeTruthy();
    expect(screen.queryByText("✓")).toBeNull();
  });

  it("keeps the words in the field, with a notice, when the plugin could not keep them", async () => {
    ipc.capture = { rejects: { code: "captureFailed" } };
    const field = await inJot();

    await userEvent.type(field, "still mine{Enter}");

    expect(await screen.findByText(t("captureFailed"))).toBeTruthy();
    const back = await screen.findByRole("textbox", { name: "Say it" });
    expect((back as HTMLInputElement).value).toBe("still mine");
    expect(heldNow()["plugin:notebook/note"].text).toBe("still mine");
    expect(screen.queryByText("✓")).toBeNull();
  });

  it("says the words were not kept, once the notice is gone, and Enter sends them again", async () => {
    ipc.capture = { rejects: { code: "captureFailed" } };
    const field = await inJot();
    await userEvent.type(field, "again please{Enter}");
    await screen.findByText(t("captureFailed"));

    // Round the modes and back to this one.
    await userEvent.keyboard("{Tab}{Tab}{Tab}");
    expect(pressed()).toEqual(["Jot"]);
    expect(screen.getByText(t("captureHeld"))).toBeTruthy();
    ipc.capture = "ok";
    await userEvent.type(screen.getByRole("textbox", { name: "Say it" }), "{Enter}");

    expect(await screen.findByText("✓")).toBeTruthy();
    expect(sent("plugin_capture").map((one) => one.args.text)).toEqual([
      "again please",
      "again please",
    ]);
    expect(heldNow()).toEqual({});
  });

  it("says what the plugin said under its name, and never notes it down as a trouble", async () => {
    ipc.capture = { rejects: { code: "captureSaid", name: "The book is full" } };
    const field = await inJot();

    await userEvent.type(field, "private words{Enter}");

    expect(await screen.findByText(fill("captureSaid", "Notebook: The book is full"))).toBeTruthy();
    expect(sent("note_trouble")).toEqual([]);
  });

  it("says the words may be kept, and not that they were not, once the plugin never answered", async () => {
    ipc.capture = { rejects: { code: "captureSlow" } };
    await userEvent.type(await inJot(), "maybe there{Enter}");
    await screen.findByText(t("captureSlow"));

    ipc.asked = "plugin:notebook/note";
    act(() => win.focus?.({ payload: true }));

    await waitFor(() => expect(screen.getByText(t("captureSlow"))).toBeTruthy());
    expect(screen.queryByText(t("captureHeld"))).toBeNull();
    expect(heldNow()["plugin:notebook/note"]).toMatchObject({ text: "maybe there", sent: true });
  });

  it("notes down a refusal of Tisty's own, as it does for the rest", async () => {
    ipc.capture = { rejects: { code: "captureSlow" } };
    const field = await inJot();

    await userEvent.type(field, "words{Enter}");

    expect(await screen.findByText(t("captureSlow"))).toBeTruthy();
    await waitFor(() => expect(sent("note_trouble").length).toBe(1));
    expect(sent("note_trouble")[0].args).toMatchObject({ code: "captureSlow" });
  });

  it("holds them to the most the mode takes", async () => {
    ipc.modes = [community({ captures: [{ ...note, most: 12 }] })];

    const field = await inJot();

    expect(field.getAttribute("maxlength")).toBe("12");
  });

  it("sends nothing for an empty field", async () => {
    const field = await inJot();

    await userEvent.type(field, "   {Enter}");

    expect(sent("plugin_capture")).toEqual([]);
  });

  it("finds the words back after the window lost the focus and came back, when the plugin failed meanwhile", async () => {
    ipc.capture = "wait";
    const field = await inJot();
    await userEvent.type(field, "do not lose me{Enter}");
    await waitFor(() => expect(ipc.waiting.length).toBe(1));

    act(() => win.focus?.({ payload: false }));
    act(() => win.focus?.({ payload: true }));
    act(() => win.heard.door?.({ payload: { door: "plugin:notebook/note", again: false } }));
    await act(async () => ipc.waiting[0].reject({ code: "captureFailed" }));

    const back = await screen.findByRole("textbox", { name: "Say it" });
    await waitFor(() => expect((back as HTMLInputElement).value).toBe("do not lose me"));
    expect(heldNow()["plugin:notebook/note"].text).toBe("do not lose me");
  });

  it("does not trample what is written in another mode when the plugin answers late", async () => {
    ipc.capture = "wait";
    const field = await inJot();
    await userEvent.type(field, "for the plugin{Enter}");
    await waitFor(() => expect(ipc.waiting.length).toBe(1));

    await userEvent.keyboard("{Shift>}{Tab}{/Shift}{Shift>}{Tab}{/Shift}");
    expect(pressed()).toEqual(["Task"]);
    await userEvent.type(screen.getByRole("textbox"), "buy milk");
    await act(async () => ipc.waiting[0].resolve());

    await waitFor(() => expect(heldNow()).toEqual({}));
    expect((screen.getByRole("textbox") as HTMLInputElement).value).toBe("buy milk");
    expect(screen.queryByText("✓")).toBeNull();
    expect(win.hidden).toBe(0);
  });

  it("tells from Task that words were left unkept, and goes back to them", async () => {
    ipc.capture = { rejects: { code: "captureFailed" } };
    const field = await inJot();
    await userEvent.type(field, "left behind{Enter}");
    await screen.findByText(t("captureFailed"));

    await userEvent.keyboard("{Tab}");
    expect(pressed()).toEqual(["Task"]);
    const left = await screen.findByRole("button", { name: fill("captureLeft", "Jot") });
    expect(screen.queryByText(t("hintDates"))).toBeNull();
    await userEvent.click(left);

    expect(pressed()).toEqual(["Jot"]);
    expect(
      ((await screen.findByRole("textbox", { name: "Say it" })) as HTMLInputElement).value,
    ).toBe("left behind");
  });

  it("clears the plugin's notice when another mode is chosen with the mouse, as Tab does", async () => {
    ipc.capture = { rejects: { code: "captureFailed" } };
    const field = await inJot();
    await userEvent.type(field, "left behind{Enter}");
    await screen.findByText(t("captureFailed"));

    await userEvent.click(screen.getByRole("button", { name: "Task" }));

    expect(screen.queryByText(t("captureFailed"))).toBeNull();
    expect(await screen.findByRole("button", { name: fill("captureLeft", "Jot") })).toBeTruthy();
  });

  it("keeps a mode whose plugin went away while it holds unkept words, and drops it once they are cleared", async () => {
    ipc.capture = { rejects: { code: "captureOff" } };
    const field = await inJot();
    await userEvent.type(field, "orphan{Enter}");
    await screen.findByText(t("captureOff"));

    ipc.asked = "plugin:notebook/note";
    ipc.modes = [];
    act(() => win.focus?.({ payload: false }));
    act(() => win.focus?.({ payload: true }));
    await waitFor(() => expect(sent("plugin_captures").length).toBe(2));

    const left = fill("captureUnsaved", "Jot");
    await waitFor(() => expect(names()).toContain(left));
    const back = await screen.findByRole("textbox", { name: "Say it" });
    expect((back as HTMLInputElement).value).toBe("orphan");
    expect(pressed()).toEqual([left]);
    expect(await screen.findByText(t("captureWasHeld"))).toBeTruthy();
    expect(screen.getByRole("button", { name: t("copyIt") })).toBeTruthy();

    await userEvent.clear(back);

    await waitFor(() => expect(names()).not.toContain(left));
    expect(heldNow()).toEqual({});
    expect(pressed()).toEqual(["Task"]);
  });

  it("offers the mode again from the plugin if it comes back while the words are held", async () => {
    ipc.capture = { rejects: { code: "captureFailed" } };
    const field = await inJot();
    await userEvent.type(field, "kept{Enter}");
    await screen.findByText(t("captureFailed"));

    act(() => win.focus?.({ payload: true }));

    await waitFor(() => expect(sent("plugin_captures").length).toBe(2));
    expect(names().filter((one) => one === "Jot")).toHaveLength(1);
    expect(within(document.body).getAllByRole("textbox")).toHaveLength(1);
  });
});

describe("the modes of Ideas and the Diary", () => {
  const idea = {
    id: "idea",
    title: "Idea",
    icon: "pencil",
    hint: "Its idea",
    to: "Ideas",
    most: 9,
    shortcut: true,
  };
  const day = { id: "day", title: "Diary", icon: "leaf", hint: "Its day", to: "today" };
  const ideas = (over: Record<string, unknown> = {}) =>
    community({ plugin: "ideas", name: "Ideas", official: true, captures: [idea], ...over });
  const diary = () =>
    community({ plugin: "diary", name: "Diary", official: true, captures: [day] });
  const door = (named: string, again = false) =>
    act(() => win.heard.door?.({ payload: { door: named, again } }));
  const asked = (times: number) =>
    waitFor(() => expect(sent("plugin_captures").length).toBe(times));

  beforeEach(() => {
    ipc.modes = [diary(), ideas(), community()];
  });

  it("are shown once, each in its place", async () => {
    render(<Quick />);
    await jotMode();

    expect(names()).toEqual(["Task", "Diary", "Idea", "Jot"]);
    for (const [name, hint] of [
      ["Diary", "Its day"],
      ["Idea", "Its idea"],
    ]) {
      await userEvent.keyboard("{Tab}");
      expect(pressed()).toEqual([name]);
      expect(screen.getByRole("textbox", { name: hint })).toBeTruthy();
    }
  });

  it("open and close by the shortcut of an idea, with the keys the person chose", async () => {
    ipc.keys["plugin:ideas/idea"] = "Ctrl+Alt+I";
    render(<Quick />);
    await jotMode();

    door("plugin:ideas/idea");
    const field = await screen.findByRole("textbox", { name: "Its idea" });
    expect(await screen.findByTitle(fill("quickModeKeys", "Idea"))).toBeTruthy();
    expect(sent("shortcut").slice(-1)[0].args).toEqual({ door: "plugin:ideas/idea" });
    expect(field.getAttribute("maxlength")).toBe("9");

    await userEvent.type(field, "one{Enter}");
    await waitFor(() => expect(sent("plugin_capture").length).toBe(1));
    expect(sent("plugin_capture")[0].args).toMatchObject({ plugin: "ideas", mode: "idea" });

    win.hidden = 0;
    door("plugin:ideas/idea", true);
    expect(win.hidden).toBe(1);
  });

  // Ideas is open when the capture looks, and closed by the time the words are kept.
  const inIdeas = async (words: string) => {
    ipc.modes = [ideas()];
    render(<Quick />);
    await screen.findByRole("button", { name: "Idea" });
    door("plugin:ideas/idea");
    const field = await screen.findByRole("textbox", { name: "Its idea" });
    ipc.modes = [ideas({ open: false })];
    await userEvent.type(field, `${words}{Enter}`);
  };

  it("has a plugin closed since the last look opened again before it hands the words", async () => {
    ipc.back = [ideas()];
    await inIdeas("mine");

    await waitFor(() => expect(sent("plugin_capture")).toHaveLength(1));
    expect(win.told).toContainEqual(["pluginWanted", "ideas"]);
    expect(sent("plugin_capture")[0].args).toMatchObject({ plugin: "ideas", text: "mine" });
    expect(await screen.findByText("✓")).toBeTruthy();
    expect(heldNow()).toEqual({});
    expect(sent("capture")).toEqual([]);
  });

  it("keep the words and say the plugin did not open, and Enter tries again", async () => {
    await inIdeas("mine");

    expect(await screen.findByText(fill("captureShut", "Ideas"))).toBeTruthy();
    const field = screen.getByRole("textbox", { name: "Its idea" }) as HTMLInputElement;
    expect(field.value).toBe("mine");
    expect(heldNow()["plugin:ideas/idea"].text).toBe("mine");
    expect(pressed()).toEqual(["Idea"]);
    expect(sent("plugin_capture")).toEqual([]);

    ipc.back = [ideas()];
    await userEvent.type(field, "{Enter}");

    await waitFor(() => expect(sent("plugin_capture")).toHaveLength(1));
    await waitFor(() => expect(heldNow()).toEqual({}));
  });

  it("ask nobody to open a plugin that is already open", async () => {
    render(<Quick />);
    await jotMode();
    door("plugin:ideas/idea");
    await userEvent.type(await screen.findByRole("textbox", { name: "Its idea" }), "one{Enter}");

    await waitFor(() => expect(sent("plugin_capture")).toHaveLength(1));
    expect(win.told.some(([word]) => word === "pluginWanted")).toBe(false);
  });

  it("land on Idea from its shortcut right after start, when the open plugin is not known yet", async () => {
    ipc.modes = [];
    render(<Quick />);
    await screen.findByRole("textbox");
    await asked(1);
    expect(names()).toEqual(["Task"]);
    ipc.modes = [ideas()];

    door("plugin:ideas/idea");

    expect(await screen.findByRole("textbox", { name: "Its idea" })).toBeTruthy();
    expect(pressed()).toEqual(["Idea"]);
    expect(sent("plugin_captures")).toHaveLength(2);
  });

  it("leave a task asked for after the idea in front, though the answer comes later", async () => {
    ipc.modes = [];
    render(<Quick />);
    await screen.findByRole("textbox");
    await asked(1);
    ipc.modes = [ideas()];

    door("plugin:ideas/idea");
    door("task");

    await asked(2);
    await new Promise((done) => setTimeout(done, 20));
    expect(pressed()).toEqual(["Task"]);
  });

  it.each([
    ["no plugin takes ideas", [] as unknown[]],
    ["the plugins cannot be asked", "fail" as const],
  ])("hide from the idea shortcut, and file no task, when %s", async (_, modes) => {
    ipc.modes = modes;
    render(<Quick />);
    await screen.findByRole("textbox");
    await asked(1);
    win.hidden = 0;

    door("plugin:ideas/idea");

    await waitFor(() => expect(win.hidden).toBe(1));
    expect(fields()).toEqual([]);
    expect(sent("capture")).toEqual([]);
    expect(sent("plugin_capture")).toEqual([]);
  });

  it("land on the words held for an idea, though the plugin is gone", async () => {
    ipc.modes = [];
    heldAs("kept");
    render(<Quick />);
    const left = fill("captureUnsaved", "Idea");
    await screen.findByRole("button", { name: left });
    win.hidden = 0;

    door("plugin:ideas/idea");

    await waitFor(() => expect(pressed()).toEqual([left]));
    expect(win.hidden).toBe(0);
  });

  const heldAs = (text: string, over: Record<string, unknown> = {}) => {
    const mode = {
      ...idea,
      key: "plugin:ideas/idea" as const,
      plugin: "ideas",
      name: "Ideas",
      official: true,
      ...over,
    };
    unkept.put({ [mode.key]: { text, mode, sent: true, at: 1234 } });
  };
  const looked = async () => {
    render(<Quick />);
    await waitFor(() => expect(sent("plugin_capture_written").length).toBe(1));
    await act(async () => {});
  };

  it("does not offer again words that are already where the plugin writes", async () => {
    ipc.written = true;
    heldAs("milk");

    await looked();

    expect(sent("plugin_capture_written")[0].args).toEqual({
      plugin: "ideas",
      text: "milk",
      since: 1234,
    });
    expect(heldNow()).toEqual({});
    expect(screen.queryByText(fill("captureLeft", "Idea"))).toBeNull();
  });

  it.each([
    ["are not there", false],
    ["cannot be looked for", "fail" as const],
  ])("goes on offering words that %s", async (_, written) => {
    ipc.written = written;
    heldAs("milk");

    await looked();

    expect(heldNow()["plugin:ideas/idea"].text).toBe("milk");
  });
});

describe("the shortcut of a mode", () => {
  const door = (named: string, again = false) =>
    act(() => win.heard.door?.({ payload: { door: named, again } }));
  const keyed = { ...note, shortcut: true };

  it("pressed before the window listened opens it on that mode, with no field for a task until then", async () => {
    let told = (_door: string) => {};
    ipc.asked = new Promise((done) => {
      told = done;
    });
    render(<Quick />);
    await waitFor(() => expect(sent("plugin_captures")).toHaveLength(1));
    await act(async () => {});
    expect(fields()).toEqual([]);

    await act(async () => told("plugin:notebook/note"));

    expect(await screen.findByRole("textbox", { name: "Say it" })).toBeTruthy();
    expect(pressed()).toEqual(["Jot"]);
  });

  it.each([
    ["task", "capture"],
    ["plugin:notebook/note", "plugin_capture"],
  ])(
    "hands %s the words typed before it was known what for, and files none of them alone",
    async (to, files) => {
      render(<Quick />);
      await jotMode();
      act(() => win.focus?.({ payload: false }));
      let told = (_door: string) => {};
      ipc.asked = new Promise((done) => {
        told = done;
      });
      act(() => win.focus?.({ payload: true }));
      await userEvent.keyboard("mil{Enter}");
      expect(sent("capture")).toHaveLength(0);

      await act(async () => told(to));
      await userEvent.keyboard("k");

      expect(fields().map((one) => (one as HTMLInputElement).value)).toEqual(["milk"]);
      await userEvent.keyboard("{Enter}");
      await waitFor(() => expect(sent(files)[0]?.args.text).toBe("milk"));
    },
  );

  it("forgets the words typed while it waited once it is put away", async () => {
    render(<Quick />);
    await jotMode();
    act(() => win.focus?.({ payload: false }));
    ipc.asked = new Promise(() => {});
    act(() => win.focus?.({ payload: true }));
    await userEvent.keyboard("milk{Escape}");

    door("task");

    expect(fields().map((one) => (one as HTMLInputElement).value)).toEqual([""]);
  });

  it("keeps what is written when the event or the focus comes after the answer", async () => {
    render(<Quick />);
    await jotMode();
    act(() => win.focus?.({ payload: false }));
    ipc.asked = "plugin:notebook/note";
    await act(async () => win.focus?.({ payload: true }));
    await userEvent.type(await screen.findByRole("textbox", { name: "Say it" }), "milk");

    door("plugin:notebook/note");
    await act(async () => win.focus?.({ payload: true }));

    expect(fields().map((one) => (one as HTMLInputElement).value)).toEqual(["milk"]);
  });

  it("says it can take words once it listens", async () => {
    render(<Quick />);
    await waitFor(() => expect(sent("quick_ready").length).toBeGreaterThan(0));
    expect(win.heard.door).toBeTruthy();
    expect(screen.getByRole("textbox")).toBeTruthy();
  });

  it.each(["sow", "door"])("says it all the same when it cannot be told of %s", async (event) => {
    win.deaf = event;
    render(<Quick />);
    await waitFor(() => expect(sent("quick_ready").length).toBeGreaterThan(0));
  });

  it("shows no field from being put away until it is told what for", async () => {
    render(<Quick />);
    await jotMode();
    expect(pressed()).toEqual(["Task"]);
    ipc.asked = new Promise(() => {});

    act(() => win.focus?.({ payload: false }));
    act(() => win.focus?.({ payload: true }));
    await act(async () => {});
    expect(fields()).toEqual([]);

    door("plugin:notebook/note");
    expect(screen.getByRole("textbox", { name: "Say it" })).toBeTruthy();
  });

  it("asks what it was opened for each time it is in front, when no event says it", async () => {
    render(<Quick />);
    await jotMode();
    ipc.asked = "plugin:notebook/note";

    act(() => win.focus?.({ payload: false }));
    act(() => win.focus?.({ payload: true }));

    expect(await screen.findByRole("textbox", { name: "Say it" })).toBeTruthy();
  });

  it("never shows the keys of the mode it was on, though they come last", async () => {
    let late = (_keys: string) => {};
    ipc.keys = {
      task: new Promise<string>((done) => {
        late = done;
      }),
      "plugin:notebook/note": "Ctrl+Alt+J",
    };
    ipc.modes = [community({ captures: [keyed] })];
    render(<Quick />);
    await jotMode();
    door("plugin:notebook/note");
    await screen.findByText("Ctrl+Alt+J");

    await act(async () => late("Ctrl+Shift+Space"));

    expect(screen.queryByText("Ctrl+Shift+Space")).toBeNull();
    expect(screen.getByText("Ctrl+Alt+J")).toBeTruthy();
  });

  it("keeps the field that is being written in when the focus comes after the event", async () => {
    render(<Quick />);
    await jotMode();
    act(() => win.focus?.({ payload: false }));
    ipc.asked = new Promise(() => {});

    door("plugin:notebook/note");
    act(() => win.focus?.({ payload: true }));

    expect(screen.getByRole("textbox", { name: "Say it" })).toBeTruthy();
  });

  it("does not open on an answer that comes once it was put away", async () => {
    render(<Quick />);
    await jotMode();
    act(() => win.focus?.({ payload: false }));
    let told = (_door: string) => {};
    ipc.asked = new Promise((done) => {
      told = done;
    });
    act(() => win.focus?.({ payload: true }));
    await userEvent.keyboard("{Escape}");

    await act(async () => told("task"));

    expect(fields()).toEqual([]);
  });

  it("is never left empty when it lost the focus and is still in sight", async () => {
    render(<Quick />);
    await jotMode();
    door("plugin:notebook/note");
    ipc.asked = "plugin:notebook/note";
    win.stays = true;

    await act(async () => win.focus?.({ payload: false }));

    expect(await screen.findByRole("textbox", { name: "Say it" })).toBeTruthy();
  });

  it("comes back to the priority it was opened for", async () => {
    render(<Quick />);
    await jotMode();
    ipc.priority = "do";

    act(() => win.focus?.({ payload: false }));
    await act(async () => win.focus?.({ payload: true }));

    const invite = fill("addTo", said("do"));
    await waitFor(() => expect(document.body.innerHTML).toContain(invite));
  });

  it("goes away when it cannot know what it was opened for", async () => {
    render(<Quick />);
    await jotMode();
    act(() => win.focus?.({ payload: false }));
    ipc.asked = "fail";
    win.hidden = 0;

    await act(async () => win.focus?.({ payload: true }));

    await waitFor(() => expect(win.hidden).toBe(1));
    expect(fields()).toEqual([]);
  });

  it("goes away when nobody answers what it was opened for", async () => {
    render(<Quick />);
    await jotMode();
    act(() => win.focus?.({ payload: false }));
    ipc.asked = new Promise(() => {});
    win.hidden = 0;
    vi.useFakeTimers();
    try {
      act(() => win.focus?.({ payload: true }));
      act(() => vi.advanceTimersByTime(4900));
      expect(win.hidden).toBe(0);
      act(() => vi.advanceTimersByTime(200));
      expect(win.hidden).toBe(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("opens on the same keys pressed again while it still finds out", async () => {
    render(<Quick />);
    await jotMode();
    door("plugin:notebook/note");
    ipc.asked = new Promise(() => {});
    act(() => win.focus?.({ payload: false }));
    act(() => win.focus?.({ payload: true }));
    win.hidden = 0;

    door("plugin:notebook/note", true);

    expect(screen.getByRole("textbox", { name: "Say it" })).toBeTruthy();
    expect(win.hidden).toBe(0);
  });

  it("shows no field for a task while it finds out who takes it", async () => {
    ipc.modes = [];
    render(<Quick />);
    await screen.findByRole("textbox");
    ipc.modes = [community()];

    door("plugin:notebook/note");

    expect(fields()).toEqual([]);
    expect(await screen.findByRole("textbox", { name: "Say it" })).toBeTruthy();
  });

  it("stays on its mode when the plugins cannot be read again", async () => {
    render(<Quick />);
    await jotMode();
    door("plugin:notebook/note");
    await screen.findByRole("textbox", { name: "Say it" });
    ipc.modes = "fail";
    ipc.asked = "plugin:notebook/note";

    await act(async () => win.focus?.({ payload: true }));
    await waitFor(() => expect(sent("plugin_captures")).toHaveLength(2));
    await act(async () => {});

    expect(pressed()).toEqual(["Jot"]);
  });

  it("opens the capture on that mode, whoever's plugin it is", async () => {
    render(<Quick />);
    await jotMode();

    door("plugin:notebook/note");
    expect(await screen.findByRole("textbox", { name: "Say it" })).toBeTruthy();
    expect(pressed()).toEqual(["Jot"]);

    door("plugin:diary/day");
    expect(await screen.findByRole("textbox", { name: "A page" })).toBeTruthy();
    expect(pressed()).toEqual(["Diary"]);
  });

  it.each(["plugin:gone/note", "plugin:notebook/gone", "plugin:", "plugin:notebook", "idea", ""])(
    "hides the window on %j, never lands on a task and files nothing",
    async (named) => {
      await inJot();
      win.hidden = 0;

      door(named);

      await waitFor(() => expect(win.hidden).toBe(1));
      await act(async () => {});
      expect(fields()).toEqual([]);
      expect(sent("capture")).toEqual([]);
      expect(sent("plugin_capture")).toEqual([]);
    },
  );

  it.each([
    ["official", true],
    ["community", false],
  ])(
    "of a shut %s plugin asks for it, and holds the words when it never opens",
    async (_, official) => {
      ipc.modes = [community({ official, open: false, captures: [keyed] })];
      render(<Quick />);
      await jotMode();
      door("plugin:notebook/note");
      const field = await screen.findByRole("textbox", { name: "Say it" });

      await userEvent.type(field, "wait for me{Enter}");

      expect(await screen.findByText(fill("captureShut", "Notebook"))).toBeTruthy();
      expect(win.told).toContainEqual(["pluginWanted", "notebook"]);
      expect(heldNow()["plugin:notebook/note"]).toMatchObject({
        text: "wait for me",
        sent: false,
      });
      expect(sent("plugin_capture")).toEqual([]);
      expect(sent("capture")).toEqual([]);
    },
  );

  it("is shown for any mode that may have one, by its own name", async () => {
    ipc.modes = [community({ captures: [keyed] })];
    ipc.keys["plugin:notebook/note"] = "Ctrl+Alt+J";
    await inJot();

    const shown = await screen.findByTitle(fill("quickModeKeys", "Jot"));
    expect(shown.textContent).toBe("Ctrl+Alt+J");
    expect(sent("shortcut").slice(-1)[0].args).toEqual({ door: "plugin:notebook/note" });
  });

  it("is neither asked for nor shown for a mode that may not have one", async () => {
    ipc.keys["plugin:notebook/note"] = "Ctrl+Alt+J";
    render(<Quick />);
    await screen.findByTitle(t("quickKeys"));

    await userEvent.click(await jotMode());

    await waitFor(() => expect(screen.queryByTitle(t("quickKeys"))).toBeNull());
    expect(screen.queryByText("Ctrl+Alt+J")).toBeNull();
    expect(sent("shortcut").map((one) => one.args.door)).not.toContain("plugin:notebook/note");
  });
});

describe("a mode whose plugin is gone", () => {
  const idea = { id: "idea", title: "Idea", icon: "pencil", hint: "An idea", to: "the ideas" };
  const ideas = {
    plugin: "ideas",
    name: "Ideas",
    official: true,
    open: true,
    captures: [idea],
    locales: {},
  };

  it("goes with it, one or both, and is there again when it is back on", async () => {
    ipc.modes = [official(), ideas];
    render(<Quick />);
    await waitFor(() => expect(names()).toEqual(["Task", "Diary", "Idea"]));

    ipc.modes = [official()];
    act(() => win.focus?.({ payload: true }));
    await waitFor(() => expect(names()).toEqual(["Task", "Diary"]));

    ipc.modes = [];
    act(() => win.focus?.({ payload: true }));
    await waitFor(() => expect(names()).toEqual(["Task"]));

    ipc.modes = [official(), ideas];
    act(() => win.focus?.({ payload: true }));
    await waitFor(() => expect(names()).toEqual(["Task", "Diary", "Idea"]));
  });

  it("is still offered for the words it had not written, to be copied out", async () => {
    ipc.modes = [];
    const mode = {
      ...idea,
      key: "plugin:ideas/idea",
      plugin: "ideas",
      name: "Ideas",
      official: true,
    };
    unkept.put({ [mode.key]: { text: "once upon a time", mode } } as never);
    render(<Quick />);
    const left = fill("captureUnsaved", "Idea");
    await waitFor(() => expect(names()).toEqual(["Task", left]));

    await userEvent.click(screen.getByRole("button", { name: left }));
    await userEvent.click(screen.getByRole("button", { name: t("copyIt") }));
    expect(clipboard).toEqual(["once upon a time"]);
    expect(heldNow()["plugin:ideas/idea"].text).toBe("once upon a time");
  });
});
