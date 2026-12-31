import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import { COMMUNITY_PLUGINS } from "../featureFlags";
import { adopt, perCount, t } from "../locales";
import { readWaiting } from "../plugins/running/waiting";
import { useTongue } from "../speaking";
import Welcome from "../ui/Welcome";

Object.defineProperty(window, "innerWidth", { configurable: true, value: 1440 });

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  answers: {} as Record<string, () => Promise<unknown>>,
}));

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("./opened")).opening((cmd: string, args?: Record<string, unknown>) => {
    ipc.calls.push({ cmd, args: args ?? {} });
    return ipc.answers[cmd]?.() ?? Promise.resolve(null);
  }),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: () => Promise.resolve(() => {}) }),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    minimize: () => Promise.resolve(),
    toggleMaximize: () => Promise.resolve(),
    close: () => Promise.resolve(),
  }),
}));

vi.mock("../carrying", () => ({
  carrying: () => ({ changed: () => {}, recheck: () => {}, stop: () => {} }),
}));

const SETTLING = [
  "choose_sync",
  "sign",
  "wake_for",
  "keep_closing",
  "sow_lists",
  "guide",
  "plugins_met",
  "keep_locale",
  "view_welcomed",
  "sync_now",
];

const FIVE = ["agents", "brainsty", "diagrams", "diary", "ideas"];
const TITLE = () => perCount("welcomePlugins", FIVE.length);

const carries = (...ids: string[]) => {
  ipc.answers.officials_carried = () => Promise.resolve(ids);
};

const sent = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);
const settled = () => ipc.calls.map((one) => one.cmd).filter((cmd) => SETTLING.includes(cmd));

const press = async (name: string) => userEvent.click(await screen.findByRole("button", { name }));

const dot = () => screen.getByRole("progressbar").getAttribute("aria-valuenow");
const dots = () => screen.getByRole("progressbar").getAttribute("aria-valuemax");

const onTongue = () => screen.findByTestId("welcome-tongue-en");

const toPlugins = async () => {
  await onTongue();
  await press(t("welcomeNext"));
  await screen.findByText(TITLE());
};

const toAgents = async () => {
  await toPlugins();
  await press(t("welcomeNext"));
  await screen.findByText(t("welcomeAgents"));
};

const toDone = async () => {
  await toAgents();
  const yes = screen.getByRole<HTMLButtonElement>("button", { name: t("welcomeAgentsYes") });
  await waitFor(() => expect(yes.disabled).toBe(false));
  await userEvent.click(yes);
  await screen.findByText(t("welcomeAgentsDone"));
};

const toYours = async () => {
  await toAgents();
  await press(t("welcomeAgentsNo"));
  await screen.findByRole("dialog", { name: t("pluginsInvite") });
};

const YOURS = COMMUNITY_PLUGINS ? 1 : 0;

const STATIONS = [
  ["the language", async () => void (await onTongue())],
  ["the plugins", toPlugins],
  ["the agents", toAgents],
  ["the agents already turned on", toDone],
  ...(COMMUNITY_PLUGINS ? [["the invitation to more plugins", toYours] as const] : []),
] as const;

const replay = () => {
  const onClose = vi.fn();
  const onDone = vi.fn();
  const view = render(<Welcome onDone={onDone} onClose={onClose} />);
  return { ...view, onClose, onDone };
};

function Respoken({ onClose }: { onClose: () => void }) {
  return <Welcome key={useTongue()} onDone={onClose} onClose={onClose} />;
}

beforeEach(async () => {
  ipc.answers = {
    plugins_listed: () => Promise.resolve({ plugins: [], community: false, mermaid: null }),
  };
  await readWaiting();
  ipc.answers = {
    keepers: () => Promise.resolve([]),
    sync_state: () => Promise.resolve({ mode: "alone", meetsPlugins: false, greets: false }),
    agents_state: () => Promise.resolve({ assistants: [] }),
    agent: () => Promise.resolve({ on: true }),
    wiring: () => Promise.resolve([]),
    news: () => Promise.resolve([]),
    settle_in: () => Promise.resolve({ ran: false, brought: false, agrees: true }),
    snapshot: () => Promise.resolve({ tasks: [], lists: [], tags: [], counts: {}, locale: "en" }),
    icons: () => Promise.resolve([]),
    docs: () => Promise.resolve({ folders: [], docs: [] }),
    plugins_open: () => Promise.resolve([]),
    officials_went: () => Promise.resolve([]),
    plugin_captures: () => Promise.resolve([]),
    plugin_runs: () => Promise.resolve([]),
    place_peek: () => Promise.resolve({ fresh: true, holds: false }),
  };
  carries(...FIVE);
  ipc.calls = [];
  adopt("en");
});

describe("the welcome shown again", () => {
  it.each(STATIONS)("closes with its X on %s", async (_, reach) => {
    const { onClose, onDone } = replay();
    await reach();

    await press(t("close"));

    expect(onClose).toHaveBeenCalledTimes(1);
    expect(onDone).not.toHaveBeenCalled();
    expect(settled()).toEqual([]);
  });

  it.each(STATIONS)("closes once per Escape on %s", async (_, reach) => {
    const { onClose } = replay();
    await reach();
    screen.getByRole("button", { name: t("close") }).focus();

    await userEvent.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);

    await userEvent.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(2);
    expect(settled()).toEqual([]);
  });

  it.each(STATIONS)("hears Escape with the focus on nothing on %s", async (_, reach) => {
    const { onClose } = replay();
    await reach();
    (document.activeElement as HTMLElement | null)?.blur();

    fireEvent.keyDown(document.body, { key: "Escape" });

    expect(onClose).toHaveBeenCalledTimes(1);
    expect(settled()).toEqual([]);
  });

  it("stops hearing Escape once it is gone", async () => {
    const { onClose, unmount } = replay();
    await onTongue();

    unmount();
    fireEvent.keyDown(document.body, { key: "Escape" });

    expect(onClose).not.toHaveBeenCalled();
  });

  it("goes through the language, the plugins and the agents, and no other step", async () => {
    replay();
    await onTongue();
    expect([dot(), dots()]).toEqual(["1", `${3 + YOURS}`]);

    await press(t("welcomeNext"));
    await screen.findByText(TITLE());
    expect([dot(), dots()]).toEqual(["2", `${3 + YOURS}`]);
    expect(screen.queryByTestId("welcome-alone")).toBeNull();
    expect(screen.queryByRole("textbox", { name: t("alias") })).toBeNull();

    await press(t("welcomeNext"));
    await screen.findByText(t("welcomeAgents"));
    expect([dot(), dots()]).toEqual(["3", `${3 + YOURS}`]);

    await press(t("welcomeBack"));
    expect(await screen.findByText(TITLE())).toBeTruthy();

    await press(t("welcomeBack"));
    expect(await onTongue()).toBeTruthy();
  });

  it("goes from the language straight to the agents when no plugin is carried", async () => {
    carries();
    replay();
    await onTongue();

    await press(t("welcomeNext"));

    expect(await screen.findByText(t("welcomeAgents"))).toBeTruthy();
    expect([dot(), dots()]).toEqual(["2", `${2 + YOURS}`]);
    await press(t("welcomeBack"));
    expect(await onTongue()).toBeTruthy();
  });

  it("shows the plugins at once in the language just taken, without asking again which came", async () => {
    render(<Respoken onClose={vi.fn()} />);
    await onTongue();
    await waitFor(() => expect(sent("officials_carried")).toHaveLength(1));
    ipc.answers.officials_carried = () => new Promise(() => {});

    await userEvent.click(screen.getByTestId("welcome-tongue-es"));

    await waitFor(() => expect(sent("officials_carried")).toHaveLength(2));
    expect(screen.getByText(TITLE())).toBeTruthy();
    expect(screen.queryByTestId("welcome-tongue-es")).toBeNull();
  });

  it("can still be closed while it waits for which plugins came", async () => {
    ipc.answers.officials_carried = () => new Promise(() => {});
    const { onClose } = replay();
    await onTongue();
    await press(t("welcomeNext"));
    expect(screen.getByTestId("welcome-tongue-en").hasAttribute("disabled")).toBe(true);

    await press(t("close"));

    expect(onClose).toHaveBeenCalledTimes(1);
    expect(settled()).toEqual([]);
  });

  it("opens at the language again after closing while another one was being kept", async () => {
    let kept = () => {};
    ipc.answers.keep_locale = () =>
      new Promise((done) => {
        kept = () => done(null);
      });
    const { onClose, unmount } = replay();
    await userEvent.click(await screen.findByTestId("welcome-tongue-es"));
    await userEvent.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);
    unmount();
    await act(async () => kept());

    replay();
    expect(await onTongue()).toBeTruthy();
  });

  it("says the agents were turned on, even when it closed meanwhile", async () => {
    const onTurned = vi.fn();
    const { unmount } = render(
      <Welcome onDone={() => {}} onClose={() => {}} onTurned={onTurned} />,
    );
    await toAgents();
    const yes = screen.getByRole<HTMLButtonElement>("button", { name: t("welcomeAgentsYes") });
    await waitFor(() => expect(yes.disabled).toBe(false));
    expect(onTurned).not.toHaveBeenCalled();
    fireEvent.click(yes);
    unmount();

    await waitFor(() => expect(onTurned).toHaveBeenCalledTimes(1));
  });

  it("ends with «No, thanks» and settles nothing", async () => {
    const { onClose, onDone } = replay();
    await toAgents();

    await press(t("welcomeAgentsNo"));
    if (COMMUNITY_PLUGINS) await press(t("welcomeOver"));

    expect(onClose).toHaveBeenCalledTimes(1);
    expect(onDone).not.toHaveBeenCalled();
    expect(settled()).toEqual([]);
  });

  it("ends from the agents already turned on and settles nothing", async () => {
    const { onClose, onDone } = replay();
    await toDone();

    await press(t(COMMUNITY_PLUGINS ? "welcomeNext" : "welcomeAgentsGo"));
    if (COMMUNITY_PLUGINS) await press(t("welcomeOver"));

    expect(onClose).toHaveBeenCalledTimes(1);
    expect(onDone).not.toHaveBeenCalled();
    expect(settled()).toEqual([]);
  });

  it("goes on to the plugins after a language that draws the window anew", async () => {
    const onClose = vi.fn();
    render(<Respoken onClose={onClose} />);
    const passed: string[] = [];
    const watching = new MutationObserver(() => {
      if (document.querySelector('[data-testid="welcome-alone"]')) passed.push("copies");
      if (document.querySelector('[data-testid="welcome-agents-no"]')) passed.push("agents");
    });
    watching.observe(document.body, { childList: true, subtree: true });

    await userEvent.click(await screen.findByRole("button", { name: /^español$/i }));

    expect(await screen.findByText(TITLE())).toBeTruthy();
    watching.disconnect();
    expect(passed).toEqual([]);
    expect(onClose).not.toHaveBeenCalled();
    expect(sent("keep_locale")).toHaveLength(1);
  });
});

describe("the first welcome", () => {
  it("has no X and does not leave on Escape", async () => {
    const onDone = vi.fn();
    render(<Welcome onDone={onDone} />);
    await onTongue();

    expect(screen.queryByRole("button", { name: t("close") })).toBeNull();
    await userEvent.keyboard("{Escape}");
    fireEvent.keyDown(document.body, { key: "Escape" });

    expect(screen.getByTestId("welcome-tongue-en")).toBeTruthy();
    expect(onDone).not.toHaveBeenCalled();
  });

  it("still keeps how it wakes and closes when it is finished", async () => {
    const onDone = vi.fn();
    render(<Welcome onDone={onDone} />);
    await onTongue();
    await press(t("welcomeNext"));
    await userEvent.click(await screen.findByTestId("welcome-alone"));
    await userEvent.click(await screen.findByTestId("welcome-not-now"));
    await screen.findByText(TITLE());
    expect(screen.queryByRole("button", { name: t("close") })).toBeNull();
    await press(t("welcomeNext"));
    await screen.findByText(t("welcomeAgents"));
    expect(screen.queryByRole("button", { name: t("close") })).toBeNull();
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(onDone).not.toHaveBeenCalled();

    await press(t("welcomeAgentsNo"));
    if (COMMUNITY_PLUGINS) {
      await screen.findByRole("dialog", { name: t("pluginsInvite") });
      expect(onDone).not.toHaveBeenCalled();
      expect(sent("wake_for"), "kept before the last step").toHaveLength(1);
      expect(sent("guide")).toHaveLength(1);
      expect(screen.queryByRole("button", { name: t("welcomeBack") })).toBeNull();
      await press(t("welcomeAgentsGo"));
    }

    await waitFor(() => expect(onDone).toHaveBeenCalledTimes(1));
    expect(sent("wake_for")).toHaveLength(1);
    expect(sent("keep_closing")).toHaveLength(1);
  });
});

describe.runIf(COMMUNITY_PLUGINS)("the last step, which invites to more plugins", () => {
  const explorer = () => screen.queryByRole("dialog", { name: t("pluginsExplore") });

  beforeEach(() => {
    ipc.answers.directory_open = () =>
      Promise.resolve({ standing: "ready", community: false, issued: 1, entries: [], paused: [] });
    ipc.answers.plugin_places = () => Promise.resolve({ lists: [], folders: [] });
  });

  it("presents the five with no invitation beside them", async () => {
    replay();
    await toPlugins();

    expect(screen.queryByRole("button", { name: t("pluginsExplore") })).toBeNull();
    expect(screen.queryByText(t("pluginsInvite"))).toBeNull();
  });

  it("explores over the step and comes back to it, by its X and by Escape", async () => {
    const { onClose } = replay();
    await toYours();

    await press(t("pluginsExplore"));
    await waitFor(() => expect(explorer()).toBeTruthy());
    await userEvent.click(
      within(explorer() as HTMLElement).getByRole("button", { name: t("close") }),
    );
    expect(explorer()).toBeNull();
    expect(screen.getByRole("dialog", { name: t("pluginsInvite") })).toBeTruthy();

    await press(t("pluginsExplore"));
    await waitFor(() => expect(explorer()).toBeTruthy());
    await userEvent.keyboard("{Escape}");
    expect(explorer()).toBeNull();
    expect(screen.getByRole("dialog", { name: t("pluginsInvite") })).toBeTruthy();

    expect(onClose).not.toHaveBeenCalled();
    expect(sent("plugins_community")).toEqual([]);
  });

  it("opens the guide for authors and stays", async () => {
    const { onClose } = replay();
    await toYours();

    await userEvent.click(screen.getByRole("button", { name: new RegExp(t("pluginsCreate")) }));

    expect(sent("open_link").map((one) => one.args.url)).toEqual([t("pluginsAuthorsAt")]);
    expect(screen.getByRole("dialog", { name: t("pluginsInvite") })).toBeTruthy();
    expect(onClose).not.toHaveBeenCalled();
  });
});

describe("the welcome asked for from Help and about", () => {
  const toAbout = async () => {
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: /^settings/i }));
    await userEvent.click(await screen.findByRole("tab", { name: /help and about/i }));
    await screen.findByRole("button", { name: t("greetAgainDo") });
  };

  const gone = () => expect(screen.queryByRole("dialog")).toBeNull();

  it("opens from its button, closes on Escape where it was, and opens again", async () => {
    await toAbout();

    await press(t("greetAgainDo"));
    await onTongue();
    await userEvent.keyboard("{Escape}");

    gone();
    expect(screen.getByRole("button", { name: t("greetAgainDo") })).toBeTruthy();

    await press(t("greetAgainDo"));
    await onTongue();
    act(() => (document.activeElement as HTMLElement | null)?.blur());
    fireEvent.keyDown(document.body, { key: "Escape" });

    gone();
    expect(screen.getByRole("button", { name: t("greetAgainDo") })).toBeTruthy();
    expect(settled()).toEqual([]);
  });

  it("stays open and goes on to the plugins when another language redraws the window", async () => {
    await toAbout();
    await press(t("greetAgainDo"));

    await userEvent.click(await screen.findByRole("button", { name: /^español$/i }));

    expect(await screen.findByText(TITLE())).toBeTruthy();
    expect(screen.queryByTestId("welcome-alone")).toBeNull();
    await userEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: t("close") }),
    );
    gone();
  });
});
