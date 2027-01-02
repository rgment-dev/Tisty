import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { ScriptLine, ScriptRow, ScriptShown, ScriptsSheet } from "../api/pluginScripts";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
vi.mock("../api/pluginScripts", () => ({ pluginScriptsYes: vi.fn() }));

import { pluginScriptsYes } from "../api/pluginScripts";
import { pluginCall } from "../api/plugins";
import { fill, t } from "../locales";
import { SCRIPTS_KEEP, scripts } from "../plugins/calls/scripts/scripts";
import { handOf } from "../plugins/kept/gesture";
import { forgetNoes, NOES_IN_A_ROW } from "../plugins/kept/noes";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";
import { plainToSee } from "../ui/unseen";

const call = vi.mocked(pluginCall);
const yes = vi.mocked(pluginScriptsYes);
const ITEMS = [
  {
    script: "backup.sh",
    lines: [
      {
        line: null,
        program: "tisty",
        args: ["run-script"],
        written: { cmd: null, powershell: "& 'tisty' run-script", sh: "'tisty' run-script" },
      },
    ],
  },
];
const ARGS = { scripts: [{ name: "backup.sh", script: "tar czf notes.tgz ." }] };

const script = (over: Partial<ScriptShown> = {}): ScriptShown => ({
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
  ...over,
});

const sheet = (over: Partial<ScriptsSheet> = {}): ScriptsSheet => ({
  ticket: "ticket-1",
  print: "print-1",
  scripts: [script()],
  whole: false,
  resumes: false,
  items: [],
  ...over,
});

const plugin = {
  id: "acme",
  name: "Acme",
  granted: [SCRIPTS_KEEP],
  hears: [],
} as unknown as OpenPlugin;

const keep = (allowed = true) => {
  const hand = handOf(() => allowed);
  return scripts(plugin, hand, () => true)[SCRIPTS_KEEP].run(ARGS, undefined);
};

const settle = () => act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
const button = (word: Parameters<typeof t>[0]) => screen.getByRole("button", { name: t(word) });

let reach: ((shown?: number) => void) | undefined;

beforeEach(() => {
  forgetNoes();
  call.mockReset();
  yes.mockReset();
  yes.mockResolvedValue(ITEMS);
  reach = undefined;
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      constructor(told: (all: unknown[]) => void) {
        reach = (shown = 1) => told([{ isIntersecting: shown > 0, intersectionRatio: shown }]);
      }
      observe() {}
      disconnect() {}
    },
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("scripts a plugin asks the person to approve", () => {
  it("are kept only once the person got to the end and said yes", async () => {
    call.mockResolvedValue(sheet());
    render(<PluginAsking />);
    const asked = keep();
    await settle();

    expect(screen.getByText("tar czf notes.tgz .")).toBeTruthy();
    expect(screen.getByText(t("pluginScriptEmpty"))).toBeTruthy();
    expect(button("pluginScriptsYes")).toHaveProperty("disabled", true);
    act(() => reach?.());
    await userEvent.click(button("pluginScriptsYes"));

    expect(yes).toHaveBeenCalledWith("acme", "ticket-1");
    expect(await asked).toEqual({ answer: "done", items: ITEMS });
  });

  it("tell the plugin that something changed under a yes, and may then be asked for again", async () => {
    call.mockResolvedValue(sheet());
    yes.mockRejectedValueOnce({ code: "stopped" });
    render(<PluginAsking />);
    const asked = keep();
    const refused = expect(asked).rejects.toMatchObject({ code: "changed" });
    await settle();
    act(() => reach?.());
    await userEvent.click(button("pluginScriptsYes"));
    await screen.findByRole("alert");
    expect(screen.queryByRole("button", { name: t("pluginScriptsNo") })).toBeNull();
    await userEvent.click(button("close"));
    await refused;

    const again = keep();
    await settle();
    act(() => reach?.());
    await userEvent.click(button("pluginScriptsYes"));
    expect(await again).toEqual({ answer: "done", items: ITEMS });
  });

  it("may be approved again when they could not be written", async () => {
    call.mockResolvedValue(sheet());
    yes.mockRejectedValueOnce({ code: "unwritable" });
    render(<PluginAsking />);
    const asked = keep();
    await settle();
    act(() => reach?.());
    await userEvent.click(button("pluginScriptsYes"));
    await screen.findByRole("alert");
    await userEvent.click(button("pluginScriptsYes"));
    expect(await asked).toEqual({ answer: "done", items: ITEMS });
  });

  it("may be approved with no scrolling once all of them is in sight, from the start or on a bigger window", async () => {
    for (const before of [[], [0], [0.5]]) {
      forgetNoes();
      call.mockResolvedValue(sheet());
      render(<PluginAsking />);
      const asked = keep();
      await settle();
      for (const shown of before) act(() => reach?.(shown));
      expect(button("pluginScriptsYes")).toHaveProperty("disabled", true);
      expect(screen.getByText(t("pluginScriptsUnseen"))).toBeTruthy();

      act(() => reach?.());
      expect(button("pluginScriptsYes")).toHaveProperty("disabled", false);
      expect(screen.getByText(t("pluginScriptsSeen"))).toBeTruthy();
      act(() => reach?.(0));
      expect(button("pluginScriptsYes")).toHaveProperty("disabled", false);
      await userEvent.click(button("pluginScriptsNo"));
      await asked;
      cleanup();
    }
  });

  it("say what each line answers, what it takes from its caller and that it changed", async () => {
    const lines = [
      {
        name: "nightly",
        about: "tool_name",
        vars: { A: "1\nB=2", STYLE: "sh\u202eort" },
        answers: [
          { when: [{ of: { var: "HOLIDAY" }, there: true }], rows: null },
          {
            when: [{ of: { field: "stop" }, there: false }],
            rows: [
              {
                on: { code: 2 },
                output: { text: { text: "stop: {{errors}}", silent: "no\nreason", trim: true } },
                errors: "nothing",
                code: 0,
                stops: true,
                repeat: { times: "once", by: ["session", "turn"], told: "again" },
              },
              { on: "late", output: "as-is", errors: "as-is" },
            ],
          },
        ],
      },
    ] as const;
    const one = script({
      caller: true,
      distro: "Ubuntu",
      user: "root",
      keeps: ["PYTHONPATH"],
      again: true,
      used: "The editor, on saving\u202e",
      changesLineEnds: true,
      hangs: "Weekly plan",
      from: "/home/ana/tools/check.py",
      secret: true,
      secretInLines: true,
      lines,
    });
    const other = script({ name: "other.sh", distro: "Debian", user: "ana" });
    call.mockResolvedValue(sheet({ scripts: [one, other] }));
    render(<PluginAsking />);
    const asked = keep();
    await settle();

    for (const said of [
      fill("pluginScriptsTitle", "Acme", "2"),
      t("pluginScriptCaller"),
      t("pluginScriptAgain"),
      "ana",
      t("pluginScriptLineEnds"),
      "root",
      t("pluginScriptRoot"),
      t("pluginScriptHides"),
      fill("pluginScriptKeeps", "PYTHONPATH"),
      fill("pluginScriptVar", "HOLIDAY"),
      t("pluginScriptSkips"),
      fill("pluginScriptNoField", "stop"),
      fill("pluginScriptCode", "2"),
      "stop: {{errors}}",
      t("pluginScriptErrorsNone"),
      `${t("pluginScriptOnce")} ${fill("pluginScriptRounds", "session, turn")} ${t("pluginScriptOnceBlind")}`,
      t("pluginScriptTrim"),
      t("pluginScriptStops"),
      fill("pluginScriptAbout", "tool_name"),
      fill("pluginScriptHangs", "Weekly plan"),
      t("pluginScriptFromWhy"),
      t("pluginScriptWaits"),
      fill("pluginScriptUsed", "Acme", "The editor, on saving⟨U+202E⟩"),
      t("pluginScriptSecret"),
      t("pluginScriptSecretWays"),
      fill("pluginScriptTold", "again"),
      t("pluginScriptHeld"),
      t("pluginScriptErrorsAsIs"),
      t("pluginScriptRest"),
      t("pluginScriptWhole"),
      t("pluginScriptLate"),
      t("pluginScriptOtherwise"),
      t("pluginScriptAsIs"),
    ])
      expect(screen.getByText(said)).toBeTruthy();
    const files = [...document.querySelectorAll("dd")].map((one) => one.textContent);
    const from = `/home/ana/tools/check.py${t("pluginScriptFromWhy")}`;
    expect(files.filter((one) => one === from)).toHaveLength(1);
    // Once before the script and once with the line that carries it.
    for (const said of ["A=1⟨U+000A⟩B=2", "STYLE=sh⟨U+202E⟩ort"])
      expect(screen.getAllByText(said)).toHaveLength(2);
    expect(screen.getAllByText(fill("pluginScriptAnswers", "0"))).toHaveLength(2);
    expect(screen.getAllByText(t("pluginScriptDistroPath"))).toHaveLength(2);
    const warned = [...document.querySelectorAll("section section .text-hue-amber")].map(
      (one) => one.textContent,
    );
    expect(warned).toEqual([
      t("pluginScriptRoot"),
      t("pluginScriptSecret"),
      t("pluginScriptSecretWays"),
      fill("pluginScriptKeeps", "PYTHONPATH"),
      t("pluginScriptHides"),
    ]);
    expect(document.body.textContent).toContain("no\nreason");
    await userEvent.click(button("pluginScriptsNo"));

    expect(await asked).toEqual({ answer: "declined", items: [] });
    expect(yes).not.toHaveBeenCalled();
    expect(await keep()).toEqual({ answer: "declined", items: [] });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("ask again after a no when all they would do is resume, up to three noes in a row", async () => {
    const scripts = [script({ again: true, paused: true })];
    render(<PluginAsking />);
    const turnsDown = async () => {
      const asked = keep();
      await settle();
      await userEvent.click(button("pluginScriptsNo"));
      expect(await asked).toEqual({ answer: "declined", items: [] });
    };
    call.mockResolvedValue(sheet({ scripts, resumes: true }));
    for (let noes = 0; noes < NOES_IN_A_ROW; noes++) await turnsDown();
    expect(await keep()).toEqual({ answer: "declined", items: [] });

    forgetNoes();
    call.mockResolvedValue(sheet({ scripts: [...scripts, script({ name: "new.sh" })] }));
    await turnsDown();
    expect(await keep()).toEqual({ answer: "declined", items: [] });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(yes).not.toHaveBeenCalled();
  });

  it("say the folder they work in, and where it leads when it is a link", async () => {
    const [at, leads] = ["/home/ana/archive", "/mnt/disk/archive"];
    const scripts = [script({ name: "a.sh", at }), script({ name: "b.sh", at, leads })];
    call.mockResolvedValue(sheet({ scripts }));
    render(<PluginAsking />);
    const asked = keep();
    await settle();
    const said = document.body.textContent ?? "";
    expect(said.split(at)).toHaveLength(3);
    expect(said.split(`${t("pluginPlacesLeads")} ${leads}`)).toHaveLength(2);
    await userEvent.click(button("pluginScriptsNo"));
    await asked;
  });

  it("remind the person that they had one paused", async () => {
    call.mockResolvedValue(sheet({ scripts: [script({ again: true, paused: true })] }));
    render(<PluginAsking />);
    const asked = keep();
    await settle();
    expect(screen.getByText(t("pluginScriptWasPaused"))).toBeTruthy();
    expect(screen.queryByText(t("pluginScriptAgain"))).toBeNull();
    await userEvent.click(button("pluginScriptsNo"));
    await asked;
  });

  it("say each variable they run with outside the fold, once", async () => {
    const way = (name: string, vars: ScriptLine["vars"]) => ({ name, vars, answers: [] });
    const lines = [
      way("one", { STYLE: "short", LOOKS: "|sh x" }),
      way("two", { STYLE: "short", MORE: "a\u202eb" }),
    ];
    call.mockResolvedValue(sheet({ scripts: [script({ lines }), script({ name: "b.sh" })] }));
    render(<PluginAsking />);
    const asked = keep();
    await settle();
    expect(screen.getAllByText(t("pluginScriptVars"))).toHaveLength(1);
    const outside = [...document.querySelectorAll("pre")]
      .filter((one) => !one.closest("details"))
      .map((one) => one.textContent);
    expect(outside).toEqual(
      expect.arrayContaining(["STYLE=short", "LOOKS=|sh x", `MORE=${plainToSee("a\u202eb")}`]),
    );
    expect(outside.filter((one) => one === "STYLE=short")).toHaveLength(1);
    await userEvent.click(button("pluginScriptsNo"));
    await asked;
  });

  it("fold what each line answers under what it may do, unless some of it cannot be seen", async () => {
    const line = (name: string, over: Partial<ScriptLine> = {}): ScriptLine => ({
      name,
      vars: {},
      answers: [],
      ...over,
    });
    const says = (text: string): ScriptRow => ({
      on: { code: 2 },
      output: { text: { text, silent: "" } },
      errors: "as-is",
    });
    const nine = Array.from({ length: 9 }, (_, at) =>
      line(`way-${at}`, { answers: [{ rows: [says("{}")] }] }),
    );
    const quiet: ScriptRow = { on: "late", output: "nothing", errors: "as-is", stops: true };
    const all = line("all", {
      vars: { STYLE: "short" },
      answers: [{ when: [{ of: { var: "X" }, there: true }], rows: null }, { rows: [quiet] }],
    });
    const field = line("field", {
      answers: [{ when: [{ of: { field: "st\u200bop" }, there: true }], rows: [] }],
    });
    const again: ScriptRow = {
      on: "any-other",
      output: "as-is",
      errors: "as-is",
      repeat: { times: "not-twice", by: ["session"] },
    };
    const lines = [
      [line("plain")],
      nine,
      [all],
      [line("odd", { answers: [{ rows: [says("a\u202eb")] }] })],
      [field],
      [line("round", { answers: [{ rows: [again] }] })],
      [
        line("late", {
          answers: [{ rows: [{ ...says("It took too long."), on: "late", code: 1 }] }],
        }),
      ],
      [line("about", { about: "tool_name" })],
    ];
    const named = lines.map((one, at) => script({ name: `${at}.sh`, lines: one }));
    call.mockResolvedValue(sheet({ scripts: named }));
    render(<PluginAsking />);
    void keep();
    await settle();

    const folds = [...document.querySelectorAll("details")];
    expect(folds.map((one) => one.querySelector("summary")?.textContent)).toEqual([
      [t("pluginScriptWay"), t("pluginScriptPlain")].join(" · "),
      [fill("pluginScriptWays", "9"), t("pluginScriptMaySay")].join(" · "),
      [
        t("pluginScriptWay"),
        t("pluginScriptMaySkip"),
        t("pluginScriptMayStop"),
        t("pluginScriptMayQuiet"),
        t("pluginScriptMayHush"),
        t("pluginScriptMayVars"),
      ].join(" · "),
      [t("pluginScriptWay"), t("pluginScriptMaySay")].join(" · "),
      [t("pluginScriptWay"), t("pluginScriptPlain")].join(" · "),
      [t("pluginScriptWay"), t("pluginScriptMayCode"), t("pluginScriptMayQuiet")].join(" · "),
      [t("pluginScriptWay"), t("pluginScriptMaySay"), t("pluginScriptMayCode")].join(" · "),
      [t("pluginScriptWay"), t("pluginScriptMayAbout")].join(" · "),
    ]);
    const open = folds.map((one, at) => (one.open ? at : -1)).filter((at) => at >= 0);
    expect(open).toEqual([3, 4]);
    expect(screen.getAllByText(t("pluginScriptHides"))).toHaveLength(2);
    await userEvent.click(button("pluginScriptsNo"));
  });

  it("are not asked again when they were approved, nor without a click", async () => {
    call.mockResolvedValue(sheet({ whole: true, scripts: [], items: ITEMS }));
    render(<PluginAsking />);

    expect(await keep()).toEqual({ answer: "done", items: ITEMS });
    expect(screen.queryByRole("dialog")).toBeNull();
    call.mockClear();
    await expect(keep(false)).rejects.toMatchObject({ code: "denied" });
    expect(call).not.toHaveBeenCalled();
  });
});
