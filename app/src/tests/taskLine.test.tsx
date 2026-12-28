import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DateSpec, Repeat, Task, Whole } from "../core";
import { credit } from "../crediting";
import type { Paced } from "../deadlines";
import { cadence, whenLabel } from "../format";
import { fill, perCount, t } from "../locales";
import { said } from "../quadrants";
import { paceSaid } from "../ui/PaceBar";
import { stepsWaiting } from "../ui/stepsWaiting";
import TaskList from "../ui/TaskList";
import { knowAgents } from "../who";

vi.mock("@tauri-apps/api/core", () => ({ invoke: () => Promise.resolve([]) }));

const task = (id: string, more: Partial<Task> = {}): Task =>
  ({
    id,
    title: `task ${id}`,
    status: "open",
    priority: "unset",
    order: id,
    tags: [],
    steps: [],
    log: [],
    reminders: [],
    ...more,
  }) as Task;

const byAgent = (id: string, more: Partial<Task> = {}) =>
  task(id, { created_by: "dev_agent", created_via: "claude-code", ...more });

const day = (at: string): DateSpec => ({
  at: `${at}T09:00:00`,
  tz: "America/Santiago",
  floating: true,
  has_time: false,
});

const show = (tasks: Task[], props: Partial<React.ComponentProps<typeof TaskList>> = {}) =>
  render(<TaskList tasks={tasks} lists={[]} title="Open" onSelect={() => {}} {...props} />);

const rowOf = (id: string) =>
  document.querySelector<HTMLElement>(`[data-task="${id}"]`) as HTMLElement;

beforeEach(() => {
  localStorage.clear();
  knowAgents({ dev_agent: "canelo 39" }, { clients: { "claude-code": "Claude Code" } });
});

afterEach(() => {
  knowAgents({});
  credit("rows", "agent");
  localStorage.clear();
});

describe("what a task's row says", () => {
  it("writes a long title whole and never cuts it", () => {
    const title = "renew the certificate of every machine in the office ".repeat(8).trim();
    show([task("T", { title })]);

    const heading = screen.getByRole("heading", { level: 2, name: title });
    expect(heading.textContent).toBe(title);
    for (let one: Element | null = heading; one && one !== rowOf("T").parentElement; ) {
      expect(one.className).not.toMatch(/truncate|line-clamp|text-ellipsis|whitespace-nowrap/);
      one = one.parentElement;
    }
    const sheet = readFileSync(resolve(process.cwd(), "src/taskLine.css"), "utf8");
    expect(sheet).not.toMatch(/text-overflow|line-clamp/);
    expect(sheet).toMatch(/\.task-words \{[^}]*overflow-wrap: anywhere/);
  });

  it("stands in columns from a notebook's list on, and leaves the title some 290 of its 602", () => {
    const sheet = readFileSync(resolve(process.cwd(), "src/taskLine.css"), "utf8");
    const starts = [...sheet.matchAll(/@container \(min-width: (\d+)px\) \{/g)].map(([, at]) =>
      Number(at),
    );
    expect(starts).toEqual([576, 740, 860]);

    const tight = sheet.slice(sheet.indexOf("(min-width: 576px)"));
    const px = (name: string) => Number(new RegExp(`--${name}: (\\d+)px`).exec(tight)?.[1]);
    const [least, less] = (/--list: clamp\((\d+)px, 100cqw - (\d+)px/.exec(tight) ?? [])
      .slice(1)
      .map(Number);
    const beside = 64;
    const title =
      602 -
      beside -
      Math.max(least, 602 - less) -
      px("done") -
      px("notes") -
      px("when") -
      4 * px("gap");
    expect(title).toBeGreaterThanOrEqual(285);
  });

  it("keeps every tag of a task with five", () => {
    const tags = ["casa", "banco", "salud", "viaje", "auto"];
    show([task("T", { tags })]);

    for (const tag of tags) expect(rowOf("T").textContent).toContain(`#${tag}`);
  });

  it("says each datum of a full row, with no symbol standing for any", () => {
    const date = day("2031-03-04");
    const deadline = day("2031-05-06");
    const full = byAgent("F", {
      for_person: true,
      part_of: "W",
      list: "L",
      priority: "do",
      repeat: { from: "due", each: { every: 1, unit: "week" } },
      tags: ["casa", "banco"],
      volume: { steps: 3, steps_done: 1, journal: 2 },
      date,
      deadline,
    });
    const wholes: Record<string, Whole> = {
      W: { title: "the release", open: 1, closed: 0, working: true },
      F: { title: full.title, open: 1, closed: 1 },
    };
    show([full], {
      lists: [{ id: "L", name: "Home", order: "a0" }],
      wholes,
      heldUp: { F: true },
      standings: { F: "ahead" },
    });

    const row = rowOf("F");
    const text = row.textContent ?? "";
    for (const datum of [
      t("heldUp"),
      said("do"),
      cadence(full.repeat as Repeat),
      "#casa #banco",
      fill("waitsOn", "the release"),
      "Home",
      "1/2",
      whenLabel(date),
    ])
      expect(text).toContain(datum);
    for (const heard of [
      fill("partsClosed", "1", "2"),
      fill("roundSteps", "1", "3"),
      perCount("journalMany", 2),
      t("fieldDeadline"),
    ])
      expect(within(row).getByRole("img", { name: heard })).not.toBeNull();
    expect(row.querySelector('[data-notes="2"]')).not.toBeNull();
    expect(row.querySelector("[data-deadline]")?.textContent?.trim()).toBe(whenLabel(deadline));
    expect(row.querySelector("[data-deadline] svg")).not.toBeNull();
    expect(row.querySelector(`[title="${fill("partsClosed", "1", "2")}"]`)).not.toBeNull();
    expect(row.querySelector(`[title="${fill("roundSteps", "1", "3")}"]`)?.textContent).toBe("1/3");
    expect(text).not.toMatch(/[◇◆▣✎⚑↻↳⌂■▾▸]/);
  });

  it("keeps the steps that wait on the person beside the count of its parts", () => {
    show([task("W", { volume: { steps: 8, steps_done: 3, steps_said: 2 } })], {
      wholes: { W: { title: "task W", open: 4, closed: 0 } },
    });

    const waiting = rowOf("W").querySelector(`[title="${stepsWaiting("2")}"]`);
    expect(waiting?.textContent).toBe(`2 · ${stepsWaiting("2")}`);
    expect(rowOf("W").textContent).toContain("0/4");
    expect(rowOf("W").textContent).toContain("3/8");
  });

  it("positions no box of a row, which a click would look through a thousand times over", () => {
    const everything = byAgent("F", {
      for_person: true,
      list: "L",
      part_of: "W",
      tags: ["casa"],
      volume: { steps: 3, steps_done: 1, journal: 2 },
      date: day("2031-03-04"),
      deadline: day("2031-05-06"),
    });
    show([everything, byAgent("A")], {
      lists: [{ id: "L", name: "Home", order: "a0" }],
      wholes: { F: { title: everything.title, open: 1, closed: 1 } },
    });

    for (const row of document.querySelectorAll("[data-row]"))
      for (const box of [row, ...row.querySelectorAll("*")])
        expect(box.getAttribute("class") ?? "").not.toMatch(
          /(^| )(relative|absolute|sticky|fixed|sr-only)( |$)/,
        );
    expect(readFileSync(resolve(process.cwd(), "src/taskLine.css"), "utf8")).not.toMatch(
      /position:/,
    );
  });

  it("leaves the signature to the diamond and the spoken row under the agents' heading", () => {
    show([byAgent("A")]);

    const row = rowOf("A");
    expect(row.textContent).not.toContain("by an agent");
    expect(row.textContent).not.toContain("by Claude Code");
    expect(row.querySelector('[data-diamond="open"]')?.parentElement?.getAttribute("title")).toBe(
      `${t("agentDoesIt")} · Claude Code wrote it`,
    );
    expect(row.getAttribute("aria-label")).toContain("by Claude Code");
  });

  it("folds its parts from a button out of the tab order, and from the arrows", () => {
    show([task("W"), task("P", { part_of: "W" })], {
      wholes: { W: { title: "task W", open: 1, closed: 1 } },
    });
    const counted = fill("partsClosed", "1", "2");
    const button = screen.getByRole("button", { name: `${counted}. ${t("partsHide")}` });

    expect(button.getAttribute("aria-expanded")).toBe("true");
    expect(button.getAttribute("tabindex")).toBe("-1");
    expect(rowOf("W").querySelector(`[title="${counted}"]`)?.textContent).toBe("1/2");

    fireEvent.keyDown(rowOf("W"), { key: "ArrowLeft" });
    expect(button.getAttribute("aria-expanded")).toBe("false");
    expect(button.getAttribute("aria-label")).toBe(`${counted}. ${t("partsShow")}`);
    expect(screen.getAllByRole("listitem")).toHaveLength(1);

    fireEvent.keyDown(rowOf("W"), { key: "ArrowRight" });
    expect(button.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getAllByRole("listitem")).toHaveLength(2);
  });

  it("shows the pace of a task with nothing counted", () => {
    const paced: Paced = { pace: "behind", time: 60, done: 20 };
    show([task("T", { volume: {} })], { paces: { T: paced } });

    expect(screen.getByRole("img", { name: paceSaid(paced) })).not.toBeNull();
    expect(rowOf("T").textContent).not.toMatch(/\d\/|undefined|NaN/);
    expect(rowOf("T").querySelector('[data-pace="behind"] .task-done')?.getAttribute("title")).toBe(
      paceSaid(paced),
    );
  });
});
