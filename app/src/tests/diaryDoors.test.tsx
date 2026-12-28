import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { adopt, t } from "../locales";
import AgentsDiary from "../ui/AgentsDiary";
import type { Run } from "../ui/Card";
import DiaryDoor from "../ui/DiaryDoor";
import { IDLE } from "../ui/working";

const core = vi.hoisted(() => ({
  agents: "open",
  written: [] as string[],
  hears: new Map<string, Set<() => void>>(),
  late: null as Promise<void> | null,
  asksFrom: null as string | null,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string, args?: Record<string, string>) => {
    if (cmd === "diary_policy_set" && args && args.agents !== core.agents) {
      core.agents = args.agents;
      core.written.push(args.agents);
    }
    const said = { agents: core.agents, asksFrom: core.asksFrom, behind: [], asks: [] };
    if (cmd === "diary_policy" && core.late) await core.late;
    return said;
  },
}));

vi.mock("@tauri-apps/api/event", () => ({
  emit: () => Promise.resolve(),
  listen: (word: string, then: () => void) => {
    const all = core.hears.get(word) ?? new Set();
    core.hears.set(word, all.add(then));
    return Promise.resolve(() => all.delete(then));
  },
}));

const tells = (word: string) =>
  act(async () => {
    for (const one of core.hears.get(word) ?? []) one();
  });

const quietly: Run = (_card, work, then) => {
  void (typeof work === "function" ? work() : work).then(then);
};

const both = async () => {
  render(
    <>
      <AgentsDiary busy={IDLE} quietly={quietly} fail={vi.fn()} />
      <DiaryDoor onError={vi.fn()} />
    </>,
  );
  await screen.findByRole("radiogroup", { name: t("agentsDiary") });
};

const radio = (word: "diaryReachOpen" | "diaryReachClosed") =>
  screen.getByRole("radio", { name: t(word) }) as HTMLInputElement;

const fromTheDocument = async (word: "diaryReachOpen" | "diaryReachClosed") => {
  await userEvent.click(screen.getAllByRole("button")[0]);
  await userEvent.click(within(await screen.findByRole("menu")).getByText(t(word)));
};

beforeEach(() => {
  adopt("en");
  core.agents = "open";
  core.written = [];
  core.late = null;
  core.asksFrom = null;
});

describe("the line that says the diary is open", () => {
  it("is said while it is open, goes when it is closed and never comes back once seen", async () => {
    render(<DiaryDoor onError={vi.fn()} />);
    const line = await screen.findByRole("note");
    expect(line.textContent).toContain(t("diaryOpen"));

    core.agents = "closed";
    await tells("diaryDoor");
    expect(screen.queryByRole("note")).toBeNull();

    core.agents = "open";
    await tells("diaryDoor");
    await userEvent.click(screen.getByRole("button", { name: t("gotIt") }));
    expect(screen.queryByRole("note")).toBeNull();
    expect(JSON.parse(localStorage.getItem("tisty.diaryDoorTold") ?? "{}")).toEqual({ seen: true });

    core.agents = "closed";
    await tells("diaryDoor");
    core.agents = "open";
    await tells("diaryDoor");
    expect(screen.getByRole("button", { name: t("diaryOpen") })).toBeTruthy();
    expect(screen.queryByRole("note")).toBeNull();
  });
});

describe("the two doors of the diary", () => {
  it("opens it again from Settings after it was closed from the document", async () => {
    await both();
    await fromTheDocument("diaryReachClosed");
    await waitFor(() => expect(radio("diaryReachClosed").checked).toBe(true));

    await userEvent.click(radio("diaryReachOpen"));

    await waitFor(() => expect(screen.getByRole("button", { name: t("diaryOpen") })).toBeTruthy());
    expect(core.written).toEqual(["closed", "open"]);
  });

  it("changes nothing when the button of the document is only pressed", async () => {
    await both();
    await userEvent.click(screen.getByRole("button", { name: t("diaryOpen") }));

    expect(await screen.findByRole("menu")).toBeTruthy();
    expect(core.written).toEqual([]);
  });

  it("says from when «Ask me» can be chosen, where it cannot yet", async () => {
    core.asksFrom = "2027-02-01T00:00:00Z";
    await both();
    await userEvent.click(screen.getByRole("button", { name: t("diaryOpen") }));

    const menu = await screen.findByRole("menu");
    expect(within(menu).queryByText(t("diaryReachAsk"), { exact: true })).toBeNull();
    expect(menu.textContent).toContain("2027");
  });

  it.each(["diaryDoor", "stirred", "carried", "brought"])(
    "shows what is kept as soon as the window hears «%s»",
    async (word) => {
      await both();
      core.agents = "closed";
      await tells(word);

      expect(radio("diaryReachClosed").checked).toBe(true);
      expect(screen.getByRole("button", { name: t("diaryHidden") })).toBeTruthy();
    },
  );

  it("writes open when it is chosen though the page still showed it open", async () => {
    await both();
    core.agents = "closed";
    expect(radio("diaryReachOpen").checked).toBe(true);

    await userEvent.click(radio("diaryReachOpen"));

    await waitFor(() => expect(core.written).toEqual(["open"]));
  });

  it("never lets an answer read before a choice land over it", async () => {
    await both();
    let land = () => {};
    core.late = new Promise((done) => {
      land = done;
    });
    await tells("stirred");
    await userEvent.click(radio("diaryReachClosed"));
    core.late = null;
    await act(async () => land());

    await waitFor(() => expect(radio("diaryReachClosed").checked).toBe(true));
    expect(screen.getByRole("button", { name: t("diaryHidden") })).toBeTruthy();
  });
});
