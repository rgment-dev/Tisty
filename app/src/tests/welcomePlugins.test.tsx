import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { adopt, perCount, t } from "../locales";
import news from "../news.json";
import { OFFICIAL_ICONS } from "../officialIcons";
import { unmet } from "../plugins/running/met";
import { readWaiting } from "../plugins/running/waiting";
import Glyph from "../ui/Glyph";
import News from "../ui/News";
import Welcome, { CARRIED_WITHIN_MS } from "../ui/Welcome";
import { keptStopped } from "./carriedOpen";

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  answers: {} as Record<string, () => Promise<unknown>>,
}));

const flags = vi.hoisted(() => ({ community: false }));

vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  get COMMUNITY_PLUGINS() {
    return flags.community;
  },
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => {
    ipc.calls.push({ cmd, args: args ?? {} });
    return ipc.answers[cmd]?.() ?? Promise.resolve(null);
  },
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));

const FIVE = ["agents", "brainsty", "diagrams", "diary", "ideas"];
const TITLE = (count = 5) => perCount("welcomePlugins", count);

const carries = (...ids: string[]) => {
  ipc.answers.officials_carried = () => Promise.resolve(ids);
};

const sent = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);

const press = async (name: string | RegExp) =>
  userEvent.click(await screen.findByRole("button", { name }));

const dot = () => screen.getByRole("progressbar").getAttribute("aria-valuenow");
const dots = () => screen.getByRole("progressbar").getAttribute("aria-valuemax");

const toCopies = async () => {
  await press(t("welcomeNext"));
  await screen.findByTestId("welcome-alone");
};

const toSigning = async () => {
  await toCopies();
  await userEvent.click(screen.getByTestId("welcome-alone"));
  await screen.findByRole("textbox", { name: t("alias") });
};

const toPlugins = async () => {
  await toSigning();
  await press(t("welcomeNotNow"));
  await screen.findByText(TITLE());
};

const toFolder = async () => {
  await toCopies();
  await press(/cloud through a folder/i);
  await press(/google drive/i);
  await press(/save here/i);
};

beforeEach(async () => {
  ipc.answers = {
    plugins_listed: () => Promise.resolve({ plugins: [], community: false, mermaid: null }),
  };
  await readWaiting();
  flags.community = false;
  unmet();
  ipc.calls = [];
  ipc.answers = {
    keepers: () =>
      Promise.resolve([
        { key: "drive", named: "Google Drive", at: "G:/My Drive", into: "G:/My Drive/Tisty" },
      ]),
    keeper_of: () => Promise.resolve({ into: "G:/My Drive/Tisty", keeper: "plain" }),
    sync_state: () => Promise.resolve({ mode: "alone", meetsPlugins: false }),
    sync_now: () => Promise.resolve({ carried: "came", undecided: [] }),
    place_peek: () => Promise.resolve({ fresh: true, holds: false }),
    joining: () => Promise.resolve({ kin: "strangers", fresh: true, holds: false, alias: null }),
    agents_state: () => Promise.resolve({ assistants: [] }),
    wiring: () => Promise.resolve([]),
    news: () => Promise.resolve([]),
  };
  carries(...FIVE);
  adopt("en");
});

describe("the plugins step of the welcome", () => {
  it("stands between the alias and the agents", async () => {
    render(<Welcome onDone={vi.fn()} />);

    await toPlugins();

    expect(dot()).toBe("4");
    expect(dots()).toBe("5");
    expect(screen.queryByText(t("welcomePluginsSame"))).toBeNull();
    expect(screen.queryByText(t("welcomeAgents"))).toBeNull();
    for (const name of [
      "welcomePluginDiary",
      "welcomePluginIdeas",
      "welcomePluginBrain",
      "welcomePluginDiagrams",
      "welcomePluginAgents",
    ] as const) {
      expect(screen.getByText(t(name))).toBeTruthy();
    }
  });

  it("follows a signed alias too", async () => {
    render(<Welcome onDone={vi.fn()} />);
    await toSigning();
    await userEvent.type(screen.getByRole("textbox", { name: t("alias") }), "someone");

    await press(t("welcomeSigned"));

    expect(await screen.findByText(TITLE())).toBeTruthy();
  });

  it("remembers they were met and goes on to the agents", async () => {
    render(<Welcome onDone={vi.fn()} />);
    await toPlugins();
    expect(sent("plugins_met")).toHaveLength(0);

    await press(t("welcomeNext"));

    expect(await screen.findByText(t("welcomeAgents"))).toBeTruthy();
    expect(sent("plugins_met")).toHaveLength(1);
    expect(dot()).toBe("5");
  });

  it("goes on to the agents even when remembering it fails", async () => {
    ipc.answers.plugins_met = () => Promise.reject(new Error("disk full"));
    render(<Welcome onDone={vi.fn()} />);
    await toPlugins();

    await press(t("welcomeNext"));

    expect(await screen.findByText(t("welcomeAgents"))).toBeTruthy();
    expect(sent("plugins_met")).toHaveLength(1);
  });

  it("is the way back from the agents, and leads back to the alias", async () => {
    render(<Welcome onDone={vi.fn()} />);
    await toPlugins();
    await press(t("welcomeNext"));
    await screen.findByText(t("welcomeAgents"));

    await press(t("welcomeBack"));
    expect(await screen.findByText(TITLE())).toBeTruthy();

    await press(t("welcomeBack"));
    expect(await screen.findByRole("textbox", { name: t("alias") })).toBeTruthy();
  });

  it("has no way back to an alias it never asked for", async () => {
    ipc.answers.place_peek = () => Promise.resolve({ fresh: true, holds: true });
    ipc.answers.joining = () =>
      Promise.resolve({ kin: "strangers", fresh: true, holds: true, alias: "someone" });
    render(<Welcome onDone={vi.fn()} />);

    await toFolder();

    expect(await screen.findByText(TITLE())).toBeTruthy();
    expect(screen.queryByRole("button", { name: t("welcomeBack") })).toBeNull();
    expect(dots()).toBe("4");

    await press(t("welcomeNext"));
    await screen.findByText(t("welcomeAgents"));
    await press(t("welcomeBack"));
    expect(await screen.findByText(TITLE())).toBeTruthy();
  });

  it("has no way back to the alias once the copying was hidden", async () => {
    ipc.answers.sync_now = () => new Promise(() => {});
    render(<Welcome onDone={vi.fn()} />);
    await toFolder();

    await press(t("welcomeKeepWorking"));

    expect(await screen.findByText(TITLE())).toBeTruthy();
    expect(screen.queryByRole("button", { name: t("welcomeBack") })).toBeNull();
  });
});

describe("the welcome of a copy that does not carry the five", () => {
  const toAgents = async () => {
    await toSigning();
    await press(t("welcomeNotNow"));
    await screen.findByText(t("welcomeAgents"));
  };

  it("goes from the alias to the agents with none, and leaves them to be met later", async () => {
    carries();
    render(<Welcome onDone={vi.fn()} />);
    await toAgents();

    expect(dot()).toBe("4");
    expect(dots()).toBe("4");
    expect(sent("plugins_met")).toHaveLength(0);

    await press(t("welcomeBack"));
    expect(await screen.findByRole("textbox", { name: t("alias") })).toBeTruthy();
  });

  it("has no step to go back to with none and an alias it never asked for", async () => {
    carries();
    ipc.answers.place_peek = () => Promise.resolve({ fresh: true, holds: true });
    ipc.answers.joining = () =>
      Promise.resolve({ kin: "strangers", fresh: true, holds: true, alias: "someone" });
    render(<Welcome onDone={vi.fn()} />);

    await toFolder();

    await screen.findByText(t("welcomeAgents"));
    expect(dots()).toBe("3");
    expect(screen.queryByRole("button", { name: t("welcomeBack") })).toBeNull();
    expect(sent("plugins_met")).toHaveLength(0);
  });

  it("waits for which ones it carries instead of skipping their step", async () => {
    let answer = () => {};
    ipc.answers.officials_carried = () =>
      new Promise((told) => {
        answer = () => told(FIVE);
      });
    render(<Welcome onDone={vi.fn()} />);
    await toSigning();
    await press(t("welcomeNotNow"));

    expect(dots()).toBe("5");
    const held = screen.getByRole("button", { name: t("welcomeNotNow") });
    expect(held.hasAttribute("disabled")).toBe(true);
    expect(screen.queryByText(t("welcomeAgents"))).toBeNull();

    answer();
    expect(await screen.findByText(TITLE())).toBeTruthy();
  });

  it("goes on without them when the answer never comes, and an answer later takes nobody back", async () => {
    let answer = () => {};
    ipc.answers.officials_carried = () =>
      new Promise((told) => {
        answer = () => told(FIVE);
      });
    render(<Welcome onDone={vi.fn()} />);
    await toSigning();
    await press(t("welcomeNotNow"));

    await screen.findByText(t("welcomeAgents"), undefined, { timeout: CARRIED_WITHIN_MS + 2_000 });
    answer();
    await new Promise((later) => setTimeout(later, 30));

    expect(screen.getByText(t("welcomeAgents"))).toBeTruthy();
    expect(sent("plugins_met")).toHaveLength(0);
  }, 10_000);

  it("promises none when what it carries cannot be known", async () => {
    ipc.answers.officials_carried = () => Promise.reject(new Error("no"));
    render(<Welcome onDone={vi.fn()} />);
    await toAgents();

    expect(sent("plugins_met")).toHaveLength(0);
  });

  it("tells of the one it carries and of no other", async () => {
    carries("agents");
    render(<Welcome onDone={vi.fn()} />);
    await toSigning();
    await press(t("welcomeNotNow"));

    expect(await screen.findByText("Tisty comes with one plugin")).toBeTruthy();
    expect(screen.getByText(perCount("welcomePluginsWhy", 1))).toBeTruthy();
    expect(screen.getByText(t("welcomePluginAgents"))).toBeTruthy();
    expect(screen.getAllByRole("listitem")).toHaveLength(1);
  });
});

describe("the plugins for who was already welcomed", () => {
  const due = () => {
    ipc.answers.sync_state = () => Promise.resolve({ meetsPlugins: true });
  };

  it("shows the step alone, with no dots and no way back", async () => {
    due();
    render(<News onExplore={vi.fn()} />);

    expect(await screen.findByText(TITLE())).toBeTruthy();
    expect(screen.getByText(t("welcomePluginsSame"))).toBeTruthy();
    expect(screen.queryByRole("progressbar")).toBeNull();
    expect(screen.queryByRole("button", { name: t("welcomeBack") })).toBeNull();
    expect(sent("plugins_met")).toHaveLength(0);
  });

  it("stays out with none, is not taken for met, and shows once a copy carries them", async () => {
    due();
    carries();
    const first = render(<News onExplore={vi.fn()} />);
    await waitFor(() => expect(sent("officials_carried")).toHaveLength(1));
    await new Promise((later) => setTimeout(later, 20));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(sent("plugins_met")).toHaveLength(0);
    first.unmount();

    carries(...FIVE);
    render(<News onExplore={vi.fn()} />);

    expect(await screen.findByText("Tisty comes with 5 plugins")).toBeTruthy();
    expect(screen.getAllByRole("listitem")).toHaveLength(5);
  });

  it("tells only of those it carries", async () => {
    due();
    carries("diary");
    render(<News onExplore={vi.fn()} />);

    expect(await screen.findByText(TITLE(1))).toBeTruthy();
    expect(screen.getByText(t("welcomePluginDiary"))).toBeTruthy();
    expect(screen.queryByText(t("welcomePluginAgents"))).toBeNull();
  });

  it("draws each one with the icon it has in the sidebar", async () => {
    due();
    render(<News onExplore={vi.fn()} />);
    await screen.findByText(TITLE());
    const drawn = (name: string) =>
      screen.getByText(name).closest("li")?.querySelector("svg")?.innerHTML;
    const iconOf = (icon: (typeof OFFICIAL_ICONS)[keyof typeof OFFICIAL_ICONS]) =>
      render(<Glyph name={icon} />).container.querySelector("svg")?.innerHTML;

    expect(drawn(t("welcomePluginDiary"))).toBe(iconOf(OFFICIAL_ICONS.diary));
    expect(drawn(t("welcomePluginIdeas"))).toBe(iconOf(OFFICIAL_ICONS.ideas));
    expect(drawn(t("welcomePluginBrain"))).toBe(iconOf(OFFICIAL_ICONS.brainsty));
    expect(drawn(t("welcomePluginDiagrams"))).toBe(iconOf(OFFICIAL_ICONS.diagrams));
    expect(drawn(t("welcomePluginAgents"))).toBe(iconOf(OFFICIAL_ICONS.agents));
  });

  it("closes with Got it and remembers it", async () => {
    due();
    render(<News onExplore={vi.fn()} />);

    await press(t("gotIt"));

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(sent("plugins_met")).toHaveLength(1);
  });

  it("closes with Escape and remembers it", async () => {
    due();
    render(<News onExplore={vi.fn()} />);
    await screen.findByRole("dialog");

    await userEvent.keyboard("{Escape}");

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(sent("plugins_met")).toHaveLength(1);
  });

  it("never opens over the welcome, nor counts as seen by staying out", async () => {
    due();
    render(
      <>
        <Welcome onDone={() => {}} />
        <News onExplore={vi.fn()} />
      </>,
    );

    await waitFor(() => expect(sent("sync_state").length).toBeGreaterThanOrEqual(2));
    await new Promise((later) => setTimeout(later, 20));
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    expect(screen.getByText(t("welcomeTongue"))).toBeTruthy();
    expect(sent("plugins_met")).toHaveLength(0);
  });

  it.each([
    [false, 1],
    [true, 0],
  ])("tells of the community to come only while it is closed: open %s", async (open, times) => {
    flags.community = open;
    due();
    render(<News onExplore={vi.fn()} />);

    await screen.findByText(TITLE());
    expect(screen.queryAllByText(t("welcomePluginsMore"))).toHaveLength(times);
  });

  it("invites to explore and to create only where the community is let in", async () => {
    due();
    const closed = render(<News onExplore={vi.fn()} />);
    await screen.findByText(TITLE());
    expect(screen.queryByRole("region", { name: t("pluginsInvite") })).toBeNull();
    closed.unmount();

    flags.community = true;
    render(<News onExplore={vi.fn()} />);
    expect(await screen.findByRole("region", { name: t("pluginsInvite") })).toBeTruthy();
  });

  it("explores at once, is taken for met, and turns nothing on", async () => {
    flags.community = true;
    due();
    const explore = vi.fn();
    render(<News onExplore={explore} />);

    await press(t("pluginsExplore"));

    expect(explore).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(sent("plugins_met")).toHaveLength(1);
    expect(sent("plugins_community")).toHaveLength(0);
  });

  it.each([
    ["es", "https://plugins.tisty.app/es/"],
    ["en", "https://plugins.tisty.app/"],
    ["fr", "https://plugins.tisty.app/"],
  ])("opens the guide to create one in %s, and stays", async (tongue, url) => {
    adopt(tongue);
    flags.community = true;
    due();
    render(<News onExplore={vi.fn()} />);

    await press(new RegExp(t("pluginsCreate")));

    expect(sent("open_link").map((one) => one.args.url)).toEqual([url]);
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("says so when the guide cannot be opened", async () => {
    flags.community = true;
    due();
    ipc.answers.open_link = () => Promise.reject({ code: "internal" });
    render(<News onExplore={vi.fn()} />);

    await press(new RegExp(t("pluginsCreate")));

    expect(await screen.findByRole("alert")).toBeTruthy();
  });

  // Asked before the welcome ends, and answered on a slow computer once it has closed.
  const answeredLate = async (through: () => Promise<void>) => {
    let asks = 0;
    let answer = () => {};
    ipc.answers.sync_state = () => {
      asks += 1;
      const said = { mode: "alone", meetsPlugins: true };
      if (asks > 1) return Promise.resolve(said);
      return new Promise((told) => {
        answer = () => told(said);
      });
    };
    const news = render(<News onExplore={vi.fn()} />);
    await waitFor(() => expect(asks).toBe(1));
    const welcome = render(<Welcome onDone={vi.fn()} />);
    await through();
    welcome.unmount();
    answer();
    await new Promise((later) => setTimeout(later, 30));
    return news;
  };

  it.each([
    ["is still being kept", () => new Promise(() => {})],
    ["could not be kept", () => Promise.reject(new Error("full"))],
  ])("does not present them again after the welcome that did, though it %s", async (_, met) => {
    ipc.answers.plugins_met = met;
    const first = await answeredLate(async () => {
      await toPlugins();
      await press(t("welcomeNext"));
      await screen.findByText(t("welcomeAgents"));
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    first.unmount();

    render(<News onExplore={vi.fn()} />);
    await new Promise((later) => setTimeout(later, 30));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("leaves them for the next start when the welcome ended before presenting them", async () => {
    await answeredLate(async () => {
      await screen.findByRole("dialog");
    });

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(sent("plugins_met")).toHaveLength(0);
  });

  it("tries again to remember it, so the next start does not present them", async () => {
    due();
    let failures = 1;
    ipc.answers.plugins_met = () =>
      failures-- > 0 ? Promise.reject(new Error("busy")) : Promise.resolve(null);
    render(<News onExplore={vi.fn()} />);

    await press(t("gotIt"));

    await waitFor(() => expect(sent("plugins_met")).toHaveLength(2), { timeout: 3000 });
  });

  it("stays quiet for who already met them", async () => {
    render(<News onExplore={vi.fn()} />);

    await waitFor(() => expect(sent("sync_state")).toHaveLength(1));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("waits until the news are closed, so there is one dialog at a time", async () => {
    due();
    ipc.answers.news = () => Promise.resolve([news[0].version]);
    render(<News onExplore={vi.fn()} />);

    await screen.findByRole("button", { name: t("newsOk") });
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    expect(screen.queryByText(TITLE())).toBeNull();
    expect(sent("sync_state")).toHaveLength(0);

    await press(t("newsOk"));

    expect(await screen.findByText(TITLE())).toBeTruthy();
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
  });

  it("still shows when the news could not be read", async () => {
    due();
    ipc.answers.news = () => Promise.reject(new Error("unreadable"));
    render(<News onExplore={vi.fn()} />);

    expect(await screen.findByText(TITLE())).toBeTruthy();
  });

  const waits = (id: string) => {
    const kept = {
      ...keptStopped(id, { official: true, stopped: false }),
      paused: { id, version: "2.0.0" },
    };
    ipc.answers.plugins_listed = () =>
      Promise.resolve({ plugins: [kept.row], community: false, mermaid: null });
    ipc.answers.plugins_paused = () => Promise.resolve([kept.paused]);
    ipc.answers.plugin_kept = () => Promise.resolve(kept);
  };

  it("marks the paused one and no longer says that all come turned on", async () => {
    due();
    waits("diary");
    render(<News onExplore={vi.fn()} />);

    await screen.findByText(TITLE());
    expect(screen.getByText(t("welcomePluginsWaits"))).toBeTruthy();
    expect(screen.queryByText(perCount("welcomePluginsWhy", 5))).toBeNull();
    const marked = screen
      .getAllByRole("listitem")
      .filter((one) => one.textContent?.includes(t("pluginPaused")));
    expect(marked).toHaveLength(1);
    expect(marked[0].textContent).toContain(t("welcomePluginDiary"));
  });

  it("says they come turned on when the paused one is not among those it carries", async () => {
    due();
    carries("ideas");
    waits("diary");
    render(<News onExplore={vi.fn()} />);

    await screen.findByText(TITLE(1));
    expect(screen.getByText(perCount("welcomePluginsWhy", 1))).toBeTruthy();
    expect(screen.queryByText(t("pluginPaused"))).toBeNull();
  });

  it("still shows when what waits cannot be read", async () => {
    due();
    ipc.answers.plugins_listed = () => Promise.reject(new Error("unreadable"));
    render(<News onExplore={vi.fn()} />);

    expect(await screen.findByText(TITLE())).toBeTruthy();
    expect(screen.queryByText(t("pluginPaused"))).toBeNull();
  });
});
