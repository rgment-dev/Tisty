import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Said, TalkAgent, Tried } from "../api/talkAgents";
import { adopt, fill, t } from "../locales";
import { found, offered } from "../settingsRows";
import Agents from "../ui/Agents";
import AgentsProtocol from "../ui/AgentsProtocol";
import type { Run } from "../ui/Card";
import { IDLE } from "../ui/working";
import { knownFor } from "./knownFor";

const flag = vi.hoisted(() => ({ talks: true }));
vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  get PLUGIN_TALKS() {
    return flag.talks;
  },
}));

const core = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  on: true,
  agents: [] as unknown[],
  tries: (() => Promise.resolve(null)) as () => Promise<unknown>,
  keeps: (() => Promise.resolve(null)) as () => Promise<unknown>,
  folder: "D:\\notes" as string | null,
  reads: true,
  lists: true,
  here: true,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: () => Promise.resolve(core.folder) }));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args: Record<string, unknown> = {}) => {
    core.calls.push({ cmd, args });
    if (cmd === "talk_agents" && !core.reads)
      return Promise.reject({ code: 11, message: "unreadable" });
    if (cmd === "talk_agents")
      return Promise.resolve({ here: core.here, on: core.on, agents: core.agents });
    if (cmd === "talk_agents_on") core.on = args.on as boolean;
    if (cmd === "talk_agent_try") return core.tries();
    if (cmd === "talk_agent_keep") return core.keeps();
    if (cmd === "plugins_listed" && !core.lists) return Promise.reject({ code: "internal" });
    if (cmd === "plugins_listed") {
      const one = (id: string, name: string, asks: string[]) => ({
        id,
        name,
        granted: [],
        off: asks.map((it) => ({ id: it })),
      });
      const plugins = [one("talker", "Talker", ["talks.open"]), one("plain", "Plain", ["diary"])];
      return Promise.resolve({ plugins });
    }
    return Promise.resolve(null);
  },
}));

const agent = (more: Partial<TalkAgent> = {}): TalkAgent => ({
  id: "a",
  name: "Mine",
  command: "mine",
  args: ["--acp"],
  works: "apart",
  limits: { rests: 30, answers: 10, alone: 20 },
  plugins: ["talker"],
  on: true,
  program: "C:\\mine.exe",
  asks: true,
  ...more,
});
const seen = (more: Partial<Tried> = {}): Tried => ({
  program: "C:\\mine.exe",
  name: "mine-acp",
  word: "unsure",
  asks: true,
  images: true,
  resumes: false,
  ...more,
});

const quietly: Run = (_card, work, then) => {
  void (typeof work === "function" ? work() : work).then(then);
};
const shown = () => render(<AgentsProtocol busy={IDLE} quietly={quietly} fail={() => {}} />);
const sent = (cmd: string) => core.calls.filter((one) => one.cmd === cmd).map((one) => one.args);
const press = (name: string) => userEvent.click(screen.getByRole("button", { name }));
const master = () => screen.getByRole("switch", { name: t("talkAgents") });
const adding = async () => {
  shown();
  await userEvent.click(await screen.findByRole("button", { name: t("talkAgentAdd") }));
  await userEvent.type(screen.getByLabelText(t("talkAgentName")), "Mine");
  await userEvent.type(screen.getByLabelText(t("talkAgentCommand")), "mine");
};

beforeEach(() => {
  adopt("en");
  flag.talks = true;
  core.calls.length = 0;
  core.on = true;
  core.agents = [];
  core.folder = "D:\\notes";
  core.reads = true;
  core.lists = true;
  core.here = true;
  core.tries = () => Promise.resolve(seen());
  core.keeps = () => Promise.resolve(agent());
});

describe("the tab", () => {
  const tabs = () => {
    render(
      <Agents busy={IDLE} quietly={quietly} tell={() => {}} fail={() => {}} known={knownFor()} />,
    );
    return screen.getAllByRole("tab").map((one) => one.textContent);
  };

  it("comes right after the connected ones, and is found by its name", () => {
    const names = tabs();
    expect(names.indexOf(t("agentsTabProtocol"))).toBe(names.indexOf(t("agentsTabWired")) + 1);
    expect(found("ACP").map((hit) => hit.id)).toContain("talkAgents");
  });

  it("is nowhere with its flag off", () => {
    flag.talks = false;
    expect(tabs()).not.toContain(t("agentsTabProtocol"));
    expect(offered("talkAgents")).toBe(false);
  });
});

describe("the list", () => {
  it("shows only its switch while it is off", async () => {
    core.on = false;
    core.agents = [agent()];
    shown();
    await waitFor(() => expect(master()).toHaveProperty("disabled", false));
    expect(master().getAttribute("aria-checked")).toBe("false");
    expect(screen.queryByText("Mine")).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();

    await userEvent.click(master());
    expect(sent("talk_agents_on")).toEqual([{ on: true }]);
    expect(await screen.findByText("Mine")).toBeTruthy();
  });

  it("tells of each what runs, whether it asks first and which plugins may use it", async () => {
    core.agents = [
      agent(),
      agent({ id: "b", name: "Unsure", asks: false, plugins: [] }),
      agent({ id: "e", name: "Alone", plugins: [] }),
      agent({ id: "c", name: "Untried", asks: null }),
      agent({ id: "d", name: "Gone", asks: null, program: null }),
    ];
    shown();
    const row = async (name: string) => within(await screen.findByRole("listitem", { name }));
    expect((await row("Mine")).getByText("mine --acp")).toBeTruthy();
    expect((await row("Mine")).getByText(t("talkAgentWrites"))).toBeTruthy();
    expect((await row("Alone")).getByText(t("talkAgentAsks"))).toBeTruthy();
    expect(await (await row("Mine")).findByText(fill("talkAgentUsedBy", "Talker"))).toBeTruthy();
    expect((await row("Unsure")).getByText(t("talkAgentAsksNot"))).toBeTruthy();
    expect((await row("Unsure")).getByText(t("talkAgentUnused"))).toBeTruthy();
    expect((await row("Untried")).getByText(t("talkAgentUntried"))).toBeTruthy();
    expect((await row("Gone")).getByText(t("talkAgentGone"))).toBeTruthy();
  });

  it("turns one off with its switch alone", async () => {
    core.agents = [agent()];
    shown();
    await userEvent.click(await screen.findByRole("switch", { name: "Mine" }));
    expect(sent("talk_agent_on")).toEqual([{ id: "a", on: false }]);
    expect(sent("talk_agent_keep")).toEqual([]);
  });
});

describe("what it cannot do or does not know", () => {
  it("says in words that the list cannot be read", async () => {
    core.reads = false;
    const told: (string | undefined)[] = [];
    const fail = (word?: { text: string }) => told.push(word?.text);
    render(<AgentsProtocol busy={IDLE} quietly={quietly} fail={fail} />);
    await waitFor(() => expect(told).toEqual([t("talkAgentsUnreadable")]));
    expect(master()).toHaveProperty("disabled", true);
  });

  it("names one that may use it though its name is not known, and lets it be taken off", async () => {
    core.lists = false;
    core.agents = [agent({ plugins: ["paused"] })];
    shown();
    expect(await screen.findByText(fill("talkAgentUsedBy", "paused"))).toBeTruthy();
    await press(fill("talkAgentEditNamed", "Mine"));
    await userEvent.click(screen.getByLabelText("paused"));
    await press(t("saveIt"));
    expect(sent("talk_agent_keep")[0]?.said).toMatchObject({ plugins: [] });
  });
});

describe("a system that cannot hold one", () => {
  it("is told so in a sentence, with no switch that does nothing", async () => {
    core.here = false;
    core.agents = [agent()];
    shown();
    expect(await screen.findByText(t("talkAgentsNotHere"))).toBeTruthy();
    expect(screen.queryByRole("switch")).toBeNull();
    expect(screen.queryByText("Mine")).toBeNull();
  });
});

describe("removing one", () => {
  const editing = async () => {
    core.agents = [agent()];
    shown();
    const edit = fill("talkAgentEditNamed", "Mine");
    await userEvent.click(await screen.findByRole("button", { name: edit }));
    await press(t("talkAgentRemove"));
    return within(await screen.findByRole("dialog"));
  };

  it("is only there to one already added, and nothing goes without a yes", async () => {
    await adding();
    expect(screen.queryByRole("button", { name: t("talkAgentRemove") })).toBeNull();
    await press(t("cancel"));

    core.agents = [agent()];
    const asks = await editing();
    expect(asks.getByText(t("talkAgentRemoveLead"))).toBeTruthy();
    expect(asks.getByText(t("talkAgentRemoveOne"))).toBeTruthy();
    expect(asks.getByText(t("talkAgentRemoveTwo"))).toBeTruthy();
    await userEvent.click(asks.getByRole("button", { name: t("cancel") }));
    expect(sent("talk_agent_remove")).toEqual([]);
    expect(screen.getByLabelText(t("talkAgentName"))).toBeTruthy();
  });

  it("goes on a yes, back to the list", async () => {
    const asks = await editing();
    core.agents = [];
    await userEvent.click(asks.getByRole("button", { name: t("remove") }));
    expect(sent("talk_agent_remove")).toEqual([{ id: "a" }]);
    expect(await screen.findByText(t("talkAgentsNone"))).toBeTruthy();
  });
});

describe("the form", () => {
  it("starts with an empty folder, the limits agreed on and no plugin", async () => {
    await adding();
    await press(t("saveIt"));
    const said: Said = {
      name: "Mine",
      command: "mine",
      args: [],
      works: "apart",
      limits: { rests: 30, answers: 10, alone: 20 },
      plugins: [],
      on: true,
    };
    expect(sent("talk_agent_keep")).toEqual([{ id: null, said }]);
    expect(await screen.findByRole("switch", { name: t("talkAgents") })).toBeTruthy();
  });

  it("keeps each parameter as it was written, one per line", async () => {
    await adding();
    const args = screen.getByLabelText(t("talkAgentArgs"));
    await userEvent.type(args, "--acp\n\n--root=C:\\my notes ");
    await userEvent.click(screen.getByLabelText(t("talkAgentIn")));
    await press(t("talkAgentChoose"));
    await screen.findByText("D:\\notes");
    await userEvent.click(await screen.findByLabelText("Talker"));
    expect(screen.queryByLabelText("Plain")).toBeNull();
    await press(t("saveIt"));
    const [kept] = sent("talk_agent_keep");
    expect(kept?.said).toMatchObject({
      args: ["--acp", "--root=C:\\my notes "],
      works: { in: "D:\\notes" },
      plugins: ["talker"],
    });
  });

  it("tells what was seen, and forgets it once the command is another", async () => {
    await adding();
    await press(t("talkAgentTry"));
    expect(await screen.findByText(fill("talkAgentAnswered", "mine-acp"))).toBeTruthy();
    expect(screen.getByText(t("talkAgentAsks"))).toBeTruthy();
    expect(screen.getByText(t("talkAgentImages"))).toBeTruthy();
    expect(screen.queryByText(t("talkAgentResumes"))).toBeNull();

    await userEvent.type(screen.getByLabelText(t("talkAgentCommand")), "2");
    expect(screen.queryByText(fill("talkAgentAnswered", "mine-acp"))).toBeNull();
  });

  it("leaves out what a try says of the command that was there before", async () => {
    let answers: (one: Tried) => void = () => {};
    core.tries = () => new Promise((ready) => (answers = ready as typeof answers));
    await adding();
    await press(t("talkAgentTry"));
    await screen.findByText(t("talkAgentTrying"));
    await userEvent.type(screen.getByLabelText(t("talkAgentCommand")), "2");
    answers(seen());
    await waitFor(() => expect(screen.queryByText(t("talkAgentTrying"))).toBeNull());
    expect(screen.queryByText(fill("talkAgentAnswered", "mine-acp"))).toBeNull();
  });

  it("says why it could not, next to what is wrong", async () => {
    await adding();
    core.keeps = () => Promise.reject({ code: 2, message: "invalid", data: { field: "command" } });
    await press(t("saveIt"));
    expect((await screen.findByRole("alert")).textContent).toBe(t("talkAgentWrongCommand"));
    const command = screen.getByLabelText(t("talkAgentCommand"));
    expect(command.getAttribute("aria-invalid")).toBe("true");
    expect(document.activeElement).toBe(command);

    core.tries = () => Promise.reject({ code: 8, message: "missing" });
    await press(t("talkAgentTry"));
    expect(await screen.findByText(t("pluginTalkLacking"))).toBeTruthy();
    core.tries = () => Promise.resolve(seen({ word: "not-started", asks: false }));
    await press(t("talkAgentTry"));
    expect(await screen.findByText(t("talkAgentSaidNothing"))).toBeTruthy();
  });

  it("asks nothing of Tisty with a limit that is no number", async () => {
    await adding();
    await userEvent.clear(screen.getByLabelText(t("talkAgentRests")));
    await press(t("saveIt"));
    expect((await screen.findByRole("alert")).textContent).toBe(t("talkAgentWrongLimits"));
    expect(sent("talk_agent_keep")).toEqual([]);
  });

  it("goes back with nothing kept, and edits the one that was pressed", async () => {
    core.agents = [agent({ works: { in: "D:\\old" } })];
    shown();
    const edit = fill("talkAgentEditNamed", "Mine");
    await userEvent.click(await screen.findByRole("button", { name: edit }));
    expect(screen.getByText("D:\\old")).toBeTruthy();
    await press(t("cancel"));
    expect(sent("talk_agent_keep")).toEqual([]);

    await press(edit);
    await press(t("saveIt"));
    const { id: _, program: __, asks: ___, ...said } = agent({ works: { in: "D:\\old" } });
    expect(sent("talk_agent_keep")).toEqual([{ id: "a", said }]);
  });
});
