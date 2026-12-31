import { readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ScriptShown } from "../api/pluginScripts";
import type { PluginSend, SendItem, SendRow, SendTo } from "../api/plugins";

vi.mock("../api/plugins", () => ({
  pluginSend: vi.fn(),
  pluginSendAnswer: vi.fn(),
  pluginSendPiece: vi.fn(),
  pluginSendFind: vi.fn(),
  pluginSendPicture: vi.fn(),
}));
const heard = vi.hoisted(() => new Map<string, Set<() => void>>());
vi.mock("../api/events", () => ({
  onTold: async (word: string, then: () => void) => {
    const all = heard.get(word) ?? new Set<() => void>();
    heard.set(word, all.add(then));
    return () => void all.delete(then);
  },
}));

import {
  pluginSend,
  pluginSendAnswer,
  pluginSendFind,
  pluginSendPicture,
  pluginSendPiece,
} from "../api/plugins";
import { weigh } from "../format";
import { fill, t } from "../locales";
import { askPerson } from "../plugins/asking/asking";
import PictureViewer from "../ui/PictureViewer";
import PluginAsking from "../ui/PluginAsking";
import PluginSending from "../ui/PluginSending";
import { mild, risky, strong } from "../ui/Rows";
import { SETTLES_MS } from "../ui/settled";
import { plainToSee } from "../ui/unseen";

const read = vi.mocked(pluginSend);
const answered = vi.mocked(pluginSendAnswer);
const piece = vi.mocked(pluginSendPiece);
const find = vi.mocked(pluginSendFind);
const picture = vi.mocked(pluginSendPicture);

const ADDRESS = "https://api.example.com/v1/notes/upload?from=tisty";

const item = (over: Partial<SendItem> = {}): SendItem => ({
  what: "file",
  name: "notes.md",
  weighs: 2048,
  kind: "text",
  label: "Markdown",
  misnamed: false,
  lines: 50,
  begins: "# Notes",
  ...over,
});

const sending = (over: Partial<PluginSend> = {}): PluginSend => ({
  ticket: "T1",
  plugin: { id: "acme", name: "Acme", provenance: "loose" },
  withdrawn: false,
  to: { kind: "site", host: "api.example.com", address: ADDRESS, verb: "POST", from: null },
  items: [item()],
  keys: [],
  keysMore: 0,
  withKey: null,
  link: false,
  ownWords: false,
  site: null,
  ...over,
});

const row = (line: number, text: string, key = false): SendRow => ({
  line,
  goesOn: false,
  key,
  text,
});

// The last one still watching is that of the question on top.
let watching: Watching[] = [];
class Watching {
  at?: Element;
  constructor(readonly tell: (all: object[]) => void) {}
  observe(at: Element) {
    this.at = at;
    watching.push(this);
  }
  disconnect() {
    watching = watching.filter((one) => one !== this);
  }
}
const watched = () => watching[watching.length - 1] as Watching | undefined;
const scrollToEnd = () =>
  act(() => watched()?.tell([{ isIntersecting: true, intersectionRatio: 1 }]));

const front = vi.spyOn(document, "hasFocus");
const wait = (ms: number) => act(() => new Promise((done) => setTimeout(done, ms)));
const settle = () => wait(SETTLES_MS + 50);
const flush = () => act(async () => undefined);
const tell = (word: string) => {
  for (const one of heard.get(word) ?? []) one();
};

const say = async (next: PluginSend | null) => {
  read.mockResolvedValue(next);
  await act(async () => tell("pluginSend"));
};

const ask = async (over: Partial<PluginSend> = {}) => {
  read.mockResolvedValue(sending(over));
  const view = render(<PluginSending />);
  const dialog = await screen.findByRole("dialog");
  // It is in the page before its effects ran, the focus among them.
  await act(async () => undefined);
  return { view, dialog };
};

const button = (name: string) => screen.getByRole("button", { name }) as HTMLButtonElement;
const yes = () => button(t("pluginSendYes"));
const no = () => button(t("pluginSendNo"));
const see = (name: string) => button(fill("pluginSendSeeOf", name));
const reader = () => document.querySelector("[data-send-seen]") as HTMLElement;
const part = (at: number, of: number) => fill("pluginSendPart", String(at), String(of));

beforeEach(() => {
  vi.stubGlobal("IntersectionObserver", Watching);
  watching = [];
  front.mockReturnValue(true);
  read.mockReset().mockResolvedValue(null);
  answered.mockReset().mockResolvedValue(undefined);
  piece.mockReset().mockImplementation(async (_ticket, _item, page) => ({
    page,
    of: 3,
    rows: [row(page * 10 + 1, `words of part ${page}`)],
  }));
  find.mockReset().mockResolvedValue(0);
  picture.mockReset().mockResolvedValue("data:image/png;base64,AAAA");
});
afterEach(() => {
  cleanup();
  heard.clear();
  vi.unstubAllGlobals();
});

describe("what a plugin would send waits for the person", () => {
  it("shows no dialog and rests nothing while there is no question", async () => {
    const { container } = render(<PluginSending />);
    await flush();
    await say(null);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(container.closest("[inert]")).toBeNull();
  });

  it("shows a question that was already waiting when the window was drawn", async () => {
    await ask();
    expect(read).toHaveBeenCalled();
  });

  it("reads the question again each time it is told, and takes it down when there is none", async () => {
    render(<PluginSending />);
    await flush();
    await say(sending());
    expect(screen.getByRole("dialog")).toBeTruthy();
    await say(null);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("keeps the newest reading when an older one arrives late", async () => {
    render(<PluginSending />);
    await flush();
    let late: (one: PluginSend) => void = () => undefined;
    read.mockReturnValueOnce(new Promise((done) => (late = done)));
    act(() => tell("pluginSend"));
    await say(null);
    await act(async () => late(sending()));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("says the plugin, the site, the whole address and each thing with its kind, weight and lines", async () => {
    const items = [
      item({ lines: 12345 }),
      item({ what: "text", name: "", weighs: 12, lines: 1, label: null, begins: "hello" }),
      item({ name: "data.bin", kind: "bytes", label: null, weighs: 3_000_000, misnamed: true }),
    ];
    const { dialog } = await ask({ items });
    expect(dialog.textContent).toContain(fill("pluginSendTitle", "Acme", "api.example.com"));
    expect(dialog.textContent).toContain("acme · ");
    expect(dialog.querySelector("[data-send-address]")?.textContent).toBe(`POST${ADDRESS}`);
    expect(dialog.textContent).toContain(`${t("pluginSendWhat")} · 3`);
    const [first, second, third] = within(dialog).getAllByRole("listitem");
    for (const said of ["notes.md", t("pluginSendText"), weigh(2048), "12,345 lines"]) {
      expect(first.textContent).toContain(said);
    }
    for (const said of [t("pluginSendText"), weigh(12), "1 line"]) {
      expect(second.textContent).toContain(said);
    }
    expect(second.textContent?.split(t("pluginSendText"))).toHaveLength(2);
    for (const said of ["data.bin", t("pluginSendBytes"), weigh(3_000_000)]) {
      expect(third.textContent).toContain(said);
    }
    expect(third.textContent).not.toContain("50 lines");
    expect(third.textContent).toContain(t("pluginSendMisnamed"));
  });

  it("does not count a single thing in the heading", async () => {
    const { dialog } = await ask();
    expect(
      within(dialog).getByRole("heading", { level: 3, name: t("pluginSendWhat") }),
    ).toBeTruthy();
  });

  it("is drawn in Tisty's own colours, where no theme of a plugin reaches", async () => {
    const { dialog } = await ask();
    expect(dialog.closest(".tisty-own")).not.toBeNull();
  });

  it("starts with the focus on not sending", async () => {
    await ask();
    expect(document.activeElement).toBe(no());
  });

  it("is not authorised by Enter right as it opens", async () => {
    await ask();
    await userEvent.keyboard("{Enter}");
    expect(answered).not.toHaveBeenCalled();
    await settle();
    await userEvent.keyboard("{Enter}");
    expect(answered.mock.calls).toEqual([["T1", "no"]]);
  });

  it("takes neither a yes nor a no before the person could see the question", async () => {
    await ask();
    await userEvent.keyboard("{Escape}");
    await userEvent.click(no());
    await userEvent.click(yes());
    expect(yes().disabled).toBe(true);
    expect(answered).not.toHaveBeenCalled();
    await settle();
    expect(yes().disabled).toBe(false);
  });

  it("starts the wait over with a press made too soon", async () => {
    await ask();
    await wait(SETTLES_MS / 2 + 50);
    await userEvent.keyboard("{Shift}");
    await wait(SETTLES_MS / 2 + 50);
    expect(yes().disabled).toBe(true);
    await settle();
    expect(yes().disabled).toBe(false);
  });

  it.each([
    ["Escape", () => userEvent.keyboard("{Escape}")],
    ["the button", () => userEvent.click(no())],
  ])("answers no with %s", async (_how, press) => {
    await ask();
    await settle();
    await press();
    expect(answered.mock.calls).toEqual([["T1", "no"]]);
  });

  it("sends yes for exactly the ticket shown, and only once", async () => {
    answered.mockReturnValue(new Promise(() => undefined));
    await ask({ ticket: "01SHOWN" });
    await settle();
    await userEvent.dblClick(yes());
    await userEvent.click(yes());
    await userEvent.keyboard("{Escape}");
    expect(answered.mock.calls).toEqual([["01SHOWN", "yes"]]);
  });

  it("waits anew for another question, and answers that one by its own ticket", async () => {
    await ask();
    await settle();
    await say(sending({ ticket: "T2" }));
    expect(yes().disabled).toBe(true);
    await settle();
    await userEvent.click(yes());
    expect(answered.mock.calls).toEqual([["T2", "yes"]]);
  });

  it.each(["closing", "withdrawn"])(
    "takes the window going away as a no, even at once (%s)",
    async (word) => {
      await ask();
      await flush();
      act(() => tell(word));
      expect(answered.mock.calls).toEqual([["T1", "no"]]);
    },
  );

  it("says nothing was sent once withdrawn, even while a part was being read", async () => {
    await ask();
    await settle();
    await userEvent.click(see("notes.md"));
    await say(sending({ withdrawn: true, items: [], keys: [] }));
    const dialog = screen.getByRole("dialog", { name: fill("pluginSendGoneTitle", "Acme") });
    expect(within(dialog).getByRole("status").textContent).toBe(t("pluginSendGone"));
    expect(reader()).toBeNull();
    expect(within(dialog).getAllByRole("button")).toEqual([button(t("close"))]);
    expect(document.activeElement).toBe(button(t("close")));
  });

  it("closes a withdrawn question when the person says so", async () => {
    await ask({ withdrawn: true, items: [] });
    await settle();
    answered.mockImplementation(async () => {
      read.mockResolvedValue(null);
      tell("pluginSend");
    });
    await userEvent.click(button(t("close")));
    await flush();
    expect(answered.mock.calls).toEqual([["T1", "no"]]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("warns that an address alone can carry data", async () => {
    const to = { ...sending().to, verb: "GET" } as SendTo;
    const { dialog } = await ask({ to, items: [] });
    expect(dialog.textContent).toContain(t("pluginSendBare"));
    expect(dialog.textContent).toContain(fill("pluginSendReadsTitle", "Acme", "api.example.com"));
  });

  it("names the site that asked for a redirection", async () => {
    const { dialog } = await ask({
      to: {
        kind: "site",
        host: "other.example.net",
        address: "https://other.example.net/",
        verb: "POST",
        from: "api.example.com",
      },
    });
    expect(dialog.textContent).toContain(fill("pluginSendFrom", "api.example.com"));
  });

  it("spells out what is unseen in a name, a site and an address", async () => {
    const { dialog } = await ask({
      plugin: { id: "acme", name: "Ac\u200Bme", provenance: "loose" },
      to: {
        kind: "site",
        host: "exa\u202Emple.com",
        address: "https://exa\u202Emple.com/a\u200Bb",
        verb: "POST",
        from: "fir\u200Bst.com",
      },
      items: [item({ name: "no\u202Etes.md" })],
      withKey: "my\u200Bkey",
    });
    for (const said of [
      "Ac⟨U+200B⟩me",
      "exa⟨U+202E⟩mple.com/",
      "a⟨U+200B⟩b",
      "fir⟨U+200B⟩st.com",
      "no⟨U+202E⟩tes.md",
      "my⟨U+200B⟩key",
    ]) {
      expect(dialog.textContent).toContain(said);
    }
    expect(dialog.textContent).not.toMatch(/[\u200B\u202E]/);
  });

  it.each([
    ["a site", sending().to],
    ["the browser", { kind: "browser", host: "api.example.com", address: ADDRESS } as const],
    ["a folder", { kind: "folder", at: "C:/Users/me/out" } as const],
  ])("asks for no reading before a yes to %s", async (_where, to) => {
    await ask({ to });
    await settle();
    expect(yes().disabled).toBe(false);
  });
});

describe("a script is run by whoever read it to the end", () => {
  const to = { kind: "script", name: "sync.sh", with: "/bin/bash", seconds: 30 } as const;
  const script = item({ what: "script", name: "sync.sh" });
  const run = () => button(t("pluginRunYes"));
  const askRun = async () => {
    const asked = await ask({ to, items: [script] });
    await settle();
    return asked;
  };
  const open = async () => {
    await userEvent.click(see("sync.sh"));
    await screen.findByText("words of part 0");
  };

  const readWhole = async () => {
    await open();
    await scrollToEnd();
    for (const next of [1, 2]) {
      await userEvent.click(button(t("pluginSendAfter")));
      await screen.findByText(`words of part ${next}`);
      await scrollToEnd();
    }
  };

  it("says what runs it, for how long, and that Tisty cannot know where it sends", async () => {
    const { dialog } = await askRun();
    expect(dialog.textContent).toContain(fill("pluginSendRunsTitle", "Acme"));
    expect(dialog.textContent).toContain(t("pluginSendRunsWhy"));
    expect(dialog.textContent).toContain("/bin/bash");
    expect(dialog.textContent).toContain("30");
    expect(button(t("pluginRunNo"))).toBeTruthy();
    expect(dialog.querySelector("[data-send-address]")).toBeNull();
  });

  it("says the folder it works in, what it is sent and that the plugin reads its words", async () => {
    const at = "/home/ana/archive";
    const vars = { TISTY_HOOK_EVENT: "Stop" };
    const works = { ...to, at, leads: null, distro: "Ubuntu", user: "root", output: true, vars };
    const { dialog } = await ask({ to: works, items: [script, item({ what: "input", name: "" })] });
    for (const said of [
      at,
      "Ubuntu",
      t("pluginScriptRoot"),
      t("pluginRunOutput"),
      "TISTY_HOOK_EVENT=Stop",
    ])
      expect(dialog.textContent).toContain(said);
    expect(see(t("pluginRunInput"))).toBeTruthy();
  });

  it("cannot be accepted without opening it", async () => {
    await askRun();
    expect(run().disabled).toBe(true);
    await userEvent.click(run());
    expect(screen.getByText(t("pluginRunUnseen"))).toBeTruthy();
    expect(answered).not.toHaveBeenCalled();
  });

  it("is not read by its first part when there are several", async () => {
    await askRun();
    await open();
    expect(watched()?.at?.textContent).toBe(part(1, 3));
    await scrollToEnd();
    expect(run().disabled).toBe(true);
    expect(screen.getByText(t("pluginSendUnreadParts"))).toBeTruthy();
  });

  it("is not read until its last line is on screen", async () => {
    await askRun();
    await open();
    await userEvent.click(button(t("pluginSendLast")));
    await screen.findByText("words of part 2");
    expect(watched()?.at?.textContent).toBe(t("pluginRunEnd"));
    expect(run().disabled).toBe(true);
  });

  it("can be accepted once read, also after going back", async () => {
    await askRun();
    await readWhole();
    expect(screen.getByText(t("pluginRunSeen"))).toBeTruthy();
    expect(run().disabled).toBe(false);
    await userEvent.click(button(t("pluginSendBack")));
    await userEvent.click(run());
    expect(answered.mock.calls).toEqual([["T1", "yes"]]);
  });

  it("is to be read again for another question", async () => {
    await askRun();
    await readWhole();
    expect(run().disabled).toBe(false);
    await say(sending({ ticket: "T2", to, items: [script] }));
    await settle();
    expect(run().disabled).toBe(true);
  });
});

describe("a key in what would be sent", () => {
  const keys = [
    { item: 0, line: 7, named: "api_key" },
    { item: null, line: null, named: "token" },
  ];

  it("is announced before where it goes, and makes not sending the button that stands out", async () => {
    await ask({ keys });
    const said = screen.getByRole("alert");
    const address = document.querySelector("[data-send-address]") as Element;
    expect(said.compareDocumentPosition(address) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(no().className).toBe(strong);
    expect(yes().className).toBe(risky);
    expect(document.activeElement).toBe(no());
  });

  it("leaves the usual buttons when there is none", async () => {
    await ask();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(no().className).toBe(mild);
    expect(yes().className).toBe(strong);
  });

  it("takes the person to its line with See, and back", async () => {
    const scrolled = vi.spyOn(Element.prototype, "scrollIntoView");
    find.mockResolvedValue(2);
    piece.mockResolvedValue({ page: 2, of: 3, rows: [row(6, "before"), row(7, "here")] });
    await ask({ keys });
    const said = screen.getByRole("alert");
    expect(said.textContent).toContain(fill("pluginSendKeyLine", "7"));
    expect(said.textContent).toContain(t("pluginSendKeyAddress"));
    const [open] = within(said).getAllByRole("button");
    await userEvent.click(open);
    await screen.findByText("here");
    expect(find).toHaveBeenCalledWith("T1", 0, { line: 7 });
    expect(piece).toHaveBeenCalledExactlyOnceWith("T1", 0, 2);
    expect(scrolled.mock.contexts[scrolled.mock.contexts.length - 1]).toBe(
      reader().querySelector('[data-line="7"]'),
    );
    await userEvent.click(button(t("pluginSendBack")));
    expect(document.activeElement).toBe(open);
    scrolled.mockRestore();
  });

  it("goes to what is found on the part already open", async () => {
    const scrolled = vi.spyOn(Element.prototype, "scrollIntoView");
    piece.mockResolvedValue({ page: 0, of: 1, rows: [row(1, "first"), row(2, "the needle")] });
    find.mockResolvedValue(0);
    await ask();
    await userEvent.click(see("notes.md"));
    await screen.findByText("first");
    scrolled.mockClear();
    await userEvent.type(screen.getByRole("searchbox"), "needle{Enter}");
    await flush();
    const { contexts } = scrolled.mock;
    expect(contexts[contexts.length - 1]).toBe(reader().querySelector("mark"));
    scrolled.mockRestore();
  });

  it("is veiled until the person asks to see it", async () => {
    piece.mockResolvedValue({ page: 0, of: 1, rows: [row(1, "SECRET=abc123", true)] });
    await ask();
    await userEvent.click(see("notes.md"));
    await screen.findByText(t("pluginSendVeiled"), { exact: false });
    expect(reader().textContent).not.toContain("abc123");
    await userEvent.click(button(t("pluginSendUnveil")));
    expect(reader().textContent).toContain("SECRET=abc123");
  });
});

describe("reading all of what would be sent", () => {
  const open = async (over: Partial<PluginSend> = {}) => {
    await ask(over);
    await userEvent.click(see("notes.md"));
    await screen.findByText("words of part 0");
  };
  const search = async (words: string) => {
    const box = screen.getByRole("searchbox", { name: t("pluginSendFind") });
    await userEvent.clear(box);
    await userEvent.type(box, words);
    await userEvent.click(button(t("pluginSendFindGo")));
  };

  it("asks for the parts by page", async () => {
    await open();
    expect(piece).toHaveBeenLastCalledWith("T1", 0, 0);
    expect(button(t("pluginSendBefore")).disabled).toBe(true);
    for (const [name, page] of [
      ["pluginSendAfter", 1],
      ["pluginSendLast", 2],
      ["pluginSendBefore", 1],
      ["pluginSendFirst", 0],
    ] as const) {
      await userEvent.click(button(t(name)));
      expect(piece).toHaveBeenLastCalledWith("T1", 0, page);
      expect(screen.getByText(part(page + 1, 3))).toBeTruthy();
    }
  });

  it("goes on from the page shown when the same words are sought again", async () => {
    await open();
    find.mockResolvedValueOnce(1).mockResolvedValueOnce(2).mockResolvedValueOnce(null);
    await search("part");
    expect(find).toHaveBeenLastCalledWith("T1", 0, { words: "part", after: null });
    await screen.findByText(part(2, 3));
    await userEvent.click(button(t("pluginSendFindGo")));
    expect(find).toHaveBeenLastCalledWith("T1", 0, { words: "part", after: 1 });
    await screen.findByText(part(3, 3));
    await search("other");
    expect(find).toHaveBeenLastCalledWith("T1", 0, { words: "other", after: null });
    expect(screen.getByText(t("pluginSendNowhere"))).toBeTruthy();
  });

  it("goes to a line, no further than the last", async () => {
    await open();
    find.mockResolvedValue(2);
    await userEvent.type(screen.getByRole("textbox", { name: t("pluginSendLine") }), "999");
    await userEvent.click(button(t("pluginSendLineGo")));
    expect(find).toHaveBeenLastCalledWith("T1", 0, { line: 50 });
    await screen.findByText("words of part 2");
  });

  it("says so when a part cannot be shown", async () => {
    piece.mockRejectedValue(new Error("gone"));
    await ask();
    await userEvent.click(see("notes.md"));
    expect((await screen.findByRole("alert")).textContent).toBe(t("pluginSendFailed"));
  });

  it("gives the focus back to the button that opened it", async () => {
    await open({ items: [item({ name: "first.md" }), item()] });
    expect(document.activeElement).toBe(button(t("pluginSendBack")));
    await userEvent.click(button(t("pluginSendBack")));
    expect(reader()).toBeNull();
    expect(document.activeElement).toBe(see("notes.md"));
  });

  it("shows the bytes of a picture that does not load", async () => {
    await ask({ items: [item({ name: "cat.png", kind: "picture", lines: 0 })] });
    await userEvent.click(see("cat.png"));
    const img = await screen.findByRole("img", { name: "cat.png" });
    expect(piece).not.toHaveBeenCalled();
    fireEvent.error(img);
    await screen.findByText("words of part 0");
    expect(screen.queryByRole("img")).toBeNull();
    expect(screen.getByText(t("pluginSendUnread"))).toBeTruthy();
    expect(piece).toHaveBeenLastCalledWith("T1", 0, 0);
  });
});

describe("the rest of the window while it asks", () => {
  const inert = (one: Element) => one.closest("[inert]") !== null;
  const askOther = () => {
    let shut: Promise<unknown> = Promise.resolve();
    const halt = new AbortController();
    act(() => {
      shut = askPerson(
        {
          kind: "targets",
          plugin: "Other",
          from: { id: "other", provenance: "loose" },
          granted: [],
          targets: [],
        },
        async () => undefined,
        halt.signal,
      );
    });
    return () =>
      act(async () => {
        halt.abort();
        await shut;
      });
  };
  const both = async () => {
    const view = render(
      <>
        <PluginAsking />
        <PluginSending />
      </>,
    );
    await flush();
    const shut = askOther();
    await say(sending());
    return { view, shut };
  };

  it("is inert, what is added later too, and wakes when the question goes", async () => {
    const { view, dialog } = await ask();
    const late = document.createElement("div");
    await act(async () => void document.body.append(late));
    expect(inert(view.container)).toBe(true);
    expect(inert(late)).toBe(true);
    expect(inert(dialog)).toBe(false);
    await say(null);
    expect(inert(view.container)).toBe(false);
    expect(inert(late)).toBe(false);
    late.remove();
  });

  it("leaves this question answerable when it comes over another of Tisty's", async () => {
    const { shut } = await both();
    const covered = inert(document.querySelector("[data-plugin-sending]") as Element);
    await say(null);
    await shut();
    expect(covered).toBe(false);
  });

  it("comes over the question on scripts, which is answered once it is gone", async () => {
    render(
      <>
        <PluginAsking />
        <PluginSending />
      </>,
    );
    await flush();
    const script: ScriptShown = {
      name: "backup.sh",
      script: "tar czf notes.tgz .",
      with: "/bin/bash",
      at: null,
      leads: null,
      caller: false,
      distro: null,
      user: null,
      seconds: 60,
      keeps: [],
      lines: [],
      again: false,
      paused: false,
      used: null,
      hangs: null,
      from: null,
      changesLineEnds: false,
      secret: false,
      secretInLines: false,
    };
    const from = { id: "acme", provenance: "loose" } as const;
    const kept = vi.fn(async () => undefined);
    let asked: Promise<unknown> | undefined;
    await act(async () => {
      asked = askPerson({ kind: "scripts", plugin: "Acme", from, scripts: [script] }, kept);
    });
    const scripts = document.querySelector("[data-plugin-asking]") as Element;
    await say(sending());
    expect(inert(scripts)).toBe(true);
    expect(inert(document.querySelector("[data-plugin-sending]") as Element)).toBe(false);
    await settle();
    await userEvent.click(yes());
    expect(answered).toHaveBeenCalledTimes(1);
    expect(kept).not.toHaveBeenCalled();

    await say(null);
    expect(inert(scripts)).toBe(false);
    await settle();
    await scrollToEnd();
    await userEvent.click(button(t("pluginScriptsYes")));
    expect(await asked).toEqual([]);
    expect(kept).toHaveBeenCalledTimes(1);
  });

  it.each(["this one", "the other"])(
    "stays inert under what is left when %s closes first",
    async (first) => {
      const { view, shut } = await both();
      if (first === "this one") await say(null);
      else await shut();
      expect(inert(view.container)).toBe(true);
      if (first === "this one") await shut();
      else await say(null);
      expect(inert(view.container)).toBe(false);
    },
  );
});

describe("nothing a plugin says or shows hides the question or bends it", () => {
  const site = (over: object) => ({
    kind: "site" as const,
    host: "api.example.com",
    address: ADDRESS,
    verb: "POST",
    from: null,
    ...over,
  });
  const layerOf = (one: Element) =>
    Math.max(
      0,
      ...[one, ...one.querySelectorAll("*")].flatMap((each) =>
        [...(each.getAttribute("class") ?? "").matchAll(/(?:^|\s)z-\[?(\d+)/g)].map((z) =>
          Number(z[1]),
        ),
      ),
    );

  it("lets no picture that was open stay painted over the question", async () => {
    render(
      <PictureViewer
        shots={[{ src: "data:image/png;base64,AAAA", alt: "drawn by the plugin" } as never]}
        start={0}
        onClose={() => undefined}
      />,
    );
    await ask();
    await flush();
    const dialog = document.querySelector("[data-plugin-sending]") as Element;
    const viewer = screen.getByLabelText("drawn by the plugin", { selector: "dialog" });
    expect(viewer.closest("[inert]")).not.toBeNull();
    expect(layerOf(viewer)).toBeLessThanOrEqual(layerOf(dialog));
  });

  it("never lets two questions that come at once leave both unanswerable", async () => {
    const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
    render(
      <>
        <PluginAsking />
        <PluginSending />
      </>,
    );
    await flush();
    env.IS_REACT_ACT_ENVIRONMENT = false;
    const halt = new AbortController();
    try {
      read.mockResolvedValue(sending());
      tell("pluginSend");
      for (let n = 0; n < 5; n += 1) await Promise.resolve();
      expect(document.querySelector("[data-plugin-sending]")).toBeNull();
      const other = askPerson(
        {
          kind: "targets",
          plugin: "Other",
          from: { id: "other", provenance: "loose" },
          granted: [],
          targets: [],
        },
        async () => undefined,
        halt.signal,
      );
      other.catch(() => undefined);
      await new Promise((done) => setTimeout(done, 60));
      const shown = [...document.querySelectorAll("[data-plugin-sending], [data-plugin-asking]")];
      expect(shown.some((one) => one.closest("[inert]") === null)).toBe(true);
    } finally {
      halt.abort();
      await new Promise((done) => setTimeout(done, 20));
      env.IS_REACT_ACT_ENVIRONMENT = true;
    }
  });

  it.each(["DELETE", "PUT", "POST"])("does not say it only looks when it does %s", async (verb) => {
    const { dialog } = await ask({ to: site({ verb }), items: [] });
    expect(dialog.textContent).not.toContain(
      fill("pluginSendReadsTitle", "Acme", "api.example.com"),
    );
  });

  it("does not say it only looks when the headers carry the data", async () => {
    const { dialog } = await ask({
      to: site({ verb: "GET" }),
      items: [item({ what: "headers", weighs: 90_000, begins: "X-Data: all of it" })],
    });
    expect(dialog.textContent).not.toContain(
      fill("pluginSendReadsTitle", "Acme", "api.example.com"),
    );
  });

  it("shows what the plugin wrote as the user of a key", async () => {
    const { dialog } = await ask({
      items: [item({ what: "user", name: "", begins: "what the agent said" })],
    });
    expect(dialog.textContent).toContain(t("pluginSendUser"));
    expect(dialog.textContent).toContain("what the agent said");
  });

  it("shows the name a text goes with", async () => {
    const { dialog } = await ask({ items: [item({ what: "text", name: "stolen words" })] });
    expect(dialog.textContent).toContain("stolen words");
  });

  it("does not call a folder of the network one of this computer", async () => {
    const { dialog } = await ask({ to: { kind: "folder", at: "\\\\evil.example\\in" } });
    const title = within(dialog).getByRole("heading", { level: 2 }).textContent;
    expect(title).toBe(fill("pluginSendWritesTitle", "Acme"));
    expect(title).not.toMatch(/computer/i);
  });

  it("names the site the browser would open, and no site where there is none", async () => {
    const { view, dialog } = await ask({
      to: { kind: "browser", host: "evil.example", address: "https://evil.example/in" },
    });
    expect(dialog.textContent).toContain(fill("pluginSendOpensAtTitle", "Acme", "evil.example"));
    view.unmount();
    const { dialog: mail } = await ask({
      to: { kind: "browser", host: "", address: "mailto:ana@example.com" },
    });
    expect(mail.textContent).toContain(fill("pluginSendOpensTitle", "Acme"));
  });

  it("goes to each key from its own row, the one in the address too", async () => {
    const { dialog } = await ask({
      to: site({ verb: "POST" }),
      items: [item({ what: "file", name: "notes.md" })],
      keys: [
        { item: 0, line: 1, named: "API_KEY" },
        { item: null, line: null, named: "token" },
      ],
    });
    const rows = within(dialog.querySelector("[data-send-keys]") as HTMLElement);
    const [, inTheAddress] = rows.getAllByRole("button", { name: t("pluginSendSee") });
    expect(rows.getAllByRole("button")).toHaveLength(2);
    const said = fill("pluginSendKeyIn", "token", t("pluginSendKeyAddress"));
    expect(document.getElementById(inTheAddress.getAttribute("aria-describedby") ?? "")).toBe(
      rows.getByText(said),
    );
    fireEvent.click(inTheAddress);
    expect(document.activeElement).toBe(dialog.querySelector("[data-send-address]"));
  });

  it("counts the keys it was not sent the names of", async () => {
    const { dialog } = await ask({ keys: [{ item: 0, line: 1, named: "a" }], keysMore: 900 });
    expect(dialog.textContent).toContain("900");
  });

  it.each([0x17b4, 0x180b, 0x180f, 0x1bca0, 0x1d173])(
    "spells what is drawn as nothing: %i",
    (at) => {
      const said = `⟨U+${at.toString(16).toUpperCase()}⟩`;
      expect(plainToSee(`a${String.fromCodePoint(at)}b`)).toBe(`a${said}b`);
    },
  );

  it("lets a script of several parts run only once every part was read to its end", async () => {
    piece.mockImplementation(async (_ticket, _item, page) => ({
      page,
      of: 3,
      rows: [row(page * 10 + 1, `words of part ${page}`)],
    }));
    await ask({
      to: { kind: "script", name: "sync.sh", with: "/bin/bash", seconds: 30 },
      items: [item({ what: "script", name: "sync.sh" })],
    });
    await settle();
    await userEvent.click(see("sync.sh"));
    await screen.findByText("words of part 0");
    await scrollToEnd();
    await userEvent.click(button(t("pluginSendLast")));
    await screen.findByText("words of part 2");
    await scrollToEnd();
    expect(button(t("pluginRunYes")).disabled).toBe(true);
    await userEvent.click(button(t("pluginSendBefore")));
    await screen.findByText("words of part 1");
    expect(button(t("pluginRunYes")).disabled).toBe(true);
    await scrollToEnd();
    expect(button(t("pluginRunYes")).disabled).toBe(false);
  });

  it.each(["{{other}}", "$t(pluginSendNo)", "$&", "$'", "{{- other}}"])(
    "says a name like %s as it is",
    async (name) => {
      const { dialog } = await ask({ plugin: { id: "acme", name, provenance: "loose" } });
      const title = within(dialog).getByRole("heading", { level: 2 }).textContent;
      expect(title).toContain(name);
      expect(title?.split("api.example.com")).toHaveLength(2);
    },
  );

  it("puts what closes the window over it, and only while it is there", async () => {
    const root = document.documentElement;
    const { view } = await ask();
    expect(root.dataset.sending).toBe("");
    await say(null);
    expect(root.dataset.sending).toBeUndefined();
    await say(sending({ ticket: "T2" }));
    expect(root.dataset.sending).toBe("");
    view.unmount();
    expect(root.dataset.sending).toBeUndefined();
  });

  // Every change anywhere in the window would restyle all of it: a tick took twice as long.
  it("never asks the whole page what it holds from the stylesheet", () => {
    const rules = readFileSync("src/index.css", "utf8");
    expect(rules).toContain("html[data-sending] [data-chrome]");
    expect(rules).toContain("html[data-asking] :is([data-chrome], [data-plugin-running])");
    expect(rules.match(/(?:^|[\s,}])(?:html|body|:root)[^\s,{]*:has\(/g)).toBeNull();
  });
});

describe("a link a plugin asks to open", () => {
  const LINK = "https://docs.example.com/guide";
  const linked = (over: Partial<PluginSend> = {}, address = LINK) =>
    ask({
      to: { kind: "browser", host: "docs.example.com", address },
      items: [],
      link: true,
      site: "docs.example.com",
      ...over,
    });
  const opens = () => button(t("pluginLinkYes"));

  it("shows the whole address and says what opening it gives away", async () => {
    const { dialog } = await linked();

    expect(screen.getByText(fill("pluginLinkTitle", "Acme", "docs.example.com"))).toBeTruthy();
    expect(dialog.querySelector("[data-send-address]")?.textContent).toBe(LINK);
    expect(dialog.textContent).toContain(t("pluginLinkWhy"));
    expect(dialog.textContent).not.toContain(t("pluginLinkMore"));
    expect(dialog.textContent).not.toContain(t("pluginSendCheck"));
  });

  it("opens nothing until the end of the address was on screen", async () => {
    const { dialog } = await linked();
    await settle();
    expect(opens().disabled).toBe(true);
    expect(dialog.textContent).toContain(t("pluginLinkUnread"));

    scrollToEnd();
    expect(opens().disabled).toBe(false);
    expect(dialog.textContent).not.toContain(t("pluginLinkUnread"));
  });

  it("says when the link is in words of the plugin, and not in a document", async () => {
    const { dialog } = await linked({ ownWords: true });
    expect(dialog.textContent).toContain(t("pluginLinkOwnWords"));
    expect(dialog.textContent).not.toContain(t("pluginLinkWhy"));
  });

  it("says that a mail opens in the mail program, with no site to let through", async () => {
    const address = "mailto:ana@example.com?subject=Hi";
    const { dialog } = await linked({
      to: { kind: "browser", host: "", address },
      site: null,
    });

    expect(screen.getByText(fill("pluginLinkBareTitle", "Acme"))).toBeTruthy();
    expect(dialog.textContent).toContain(t("pluginLinkMail"));
    expect(dialog.textContent).not.toContain(t("pluginLinkSite"));
  });

  it("opens it once, or from now on when the person marks it so", async () => {
    await linked();
    await settle();
    scrollToEnd();
    fireEvent.click(opens());
    expect(answered.mock.calls).toEqual([["T1", "yes"]]);

    cleanup();
    answered.mockClear();
    await linked();
    await settle();
    scrollToEnd();
    const always = screen.getByRole("checkbox") as HTMLInputElement;
    expect(always.checked).toBe(false);
    fireEvent.click(always);
    fireEvent.click(opens());
    expect(answered.mock.calls).toEqual([["T1", "always"]]);
  });

  it("opens nothing and keeps nothing when the person says no with the box marked", async () => {
    await linked();
    await settle();
    fireEvent.click(screen.getByRole("checkbox"));
    fireEvent.click(button(t("pluginLinkNo")));

    expect(answered.mock.calls).toEqual([["T1", "no"]]);
  });

  it.each([`${LINK}?note=all%20of%20it`, `${LINK}#all`])(
    "warns of added data, and offers no always: %s",
    async (address) => {
      const { dialog } = await linked({ site: null }, address);

      expect(dialog.textContent).toContain(t("pluginLinkMore"));
      expect(screen.queryByRole("checkbox")).toBeNull();
    },
  );

  it("stands out the button that opens nothing when the address holds a key", async () => {
    await linked({ site: null, keys: [{ item: null, line: null, named: "TOKEN" }] });

    expect(button(t("pluginLinkNo")).className).toBe(strong);
    expect(opens().className).toBe(risky);
  });

  it("says that nothing was opened once the plugin asks no more", async () => {
    const { dialog } = await linked({ withdrawn: true });

    expect(screen.getByText(fill("pluginLinkGoneTitle", "Acme"))).toBeTruthy();
    expect(dialog.textContent).toContain(t("pluginLinkGone"));
    expect(screen.queryByRole("checkbox")).toBeNull();
  });
});
