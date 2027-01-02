import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  callToken: () => "call-1",
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  pluginLink: vi.fn(),
  pluginSees: vi.fn(),
  pluginTextFollow: vi.fn(),
  pluginTextLink: vi.fn(),
}));
vi.mock("../api/app", () => ({ copied: vi.fn() }));
vi.mock("../plugins/kept/api", async (real) => ({
  ...(await real<typeof import("../plugins/kept/api")>()),
  DOORS: {
    "texts.draw": { any: [], does: "reads" },
    "texts.openLink": { any: ["ui.open"], does: "asks" },
  },
}));

import {
  pluginCall,
  pluginCancel,
  pluginSees,
  pluginTextFollow,
  pluginTextLink,
} from "../api/plugins";
import { textLinks } from "../plugins/door/families";
import { reads as readsOf } from "../plugins/door/methods";
import { setOpener } from "../plugins/door/opening";
import { oneGesture } from "../plugins/kept/gesture";
import type { Found, Thing } from "../plugins/kept/things";
import { readsToDraw } from "../plugins/running/pictures";

const led = vi.mocked(pluginTextLink);
const goes = vi.mocked(pluginTextFollow);
const reads = vi.mocked(pluginCall);
const opened = vi.fn();
const TALKER = { id: "talker", name: "Talker", provenance: "loose" } as unknown as OpenPlugin;
const ASKED = { text: "[a](b)", link: 0 };

const pressed = (press = true, signal?: AbortSignal) => {
  const hand = oneGesture();
  if (press) hand.made();
  return textLinks(TALKER, hand, () => true)["texts.openLink"].run(ASKED, signal);
};

beforeEach(() => {
  vi.clearAllMocks();
  reads.mockResolvedValue({});
  vi.mocked(pluginSees).mockResolvedValue({ by: {} } as never);
  goes.mockResolvedValue({ answer: "done" });
  setOpener(
    (asked: Thing): Found => ({
      read: [asked.kind === "task" ? "tasks.get" : "docs.get", asked.id],
      open: () => opened(asked),
    }),
  );
});
afterEach(() => setOpener(null));

describe("a link of a text the plugin wrote", () => {
  it("hands an address to Tisty's own window by its text and number, never by where it leads", async () => {
    led.mockResolvedValue("https://a.example/x?said=secret");
    await expect(pressed()).resolves.toEqual({ answer: "done" });
    expect(goes).toHaveBeenCalledExactlyOnceWith("talker", ASKED, "call-1");

    goes.mockResolvedValue({ answer: "declined" });
    await expect(pressed()).resolves.toEqual({ answer: "declined" });
  });

  it("asks no more once its page is gone", async () => {
    led.mockResolvedValue("https://a.example/x");
    let answer: (said: { answer: "declined" }) => void = () => {};
    goes.mockReturnValue(
      new Promise((done) => {
        answer = done;
      }),
    );
    const page = new AbortController();
    const asked = pressed(true, page.signal);
    await vi.waitFor(() => expect(goes).toHaveBeenCalled());
    expect(pluginCancel).not.toHaveBeenCalled();
    page.abort();
    expect(pluginCancel).toHaveBeenCalledExactlyOnceWith("talker", "call-1");
    answer({ answer: "declined" });
    await asked;
  });

  it("asks and opens nothing without a press", async () => {
    led.mockResolvedValue("https://a.example/x");
    await expect(pressed(false)).rejects.toMatchObject({ code: "denied" });
    expect(led).not.toHaveBeenCalled();
    expect(goes).not.toHaveBeenCalled();
  });

  it.each([
    ["tisty:doc/dev_a-9", { kind: "doc", id: "dev_a-9" }],
    ["tisty://doc?id=dev_a-9", { kind: "doc", id: "dev_a-9" }],
    ["tisty:task/t1", { kind: "task", id: "t1" }],
    ["attachments/a-1a2b3c4d.pdf", { kind: "file", id: "attachments/a-1a2b3c4d.pdf" }],
  ])("opens in Tisty only what the plugin reaches, and never says which: %s", async (to, thing) => {
    led.mockResolvedValue(to);
    await expect(pressed()).resolves.toEqual({ answer: "done" });
    expect(opened).toHaveBeenCalledExactlyOnceWith(thing);

    opened.mockClear();
    reads.mockRejectedValue({ code: 8, message: "missing" });
    await expect(pressed()).resolves.toEqual({ answer: "done" });
    expect(opened).not.toHaveBeenCalled();
    expect(goes).not.toHaveBeenCalled();
  });

  it("says missing for what no page would open", async () => {
    led.mockResolvedValue("javascript:alert(1)");
    await expect(pressed()).rejects.toMatchObject({ code: "missing" });
    expect(goes).not.toHaveBeenCalled();
  });
});

describe("where a text of the plugin is drawn", () => {
  it("is everywhere but the page that draws a block, which could ask for itself without end", () => {
    expect(readsOf("talker")).toHaveProperty(["texts.draw"]);
    expect(readsToDraw("talker")).not.toHaveProperty(["texts.draw"]);
  });

  it("opens its links wherever a plugin opens anything", () => {
    const folder = resolve(process.cwd(), "src/plugins");
    const calls = resolve(folder, "calls");
    const families = readdirSync(calls).map((family) => resolve(calls, family));
    const opening = [folder, resolve(folder, "door"), resolve(folder, "running"), ...families]
      .flatMap((at) =>
        readdirSync(at)
          .filter((name) => /\.tsx?$/.test(name) && name !== "opening.ts")
          .map((name) => ({ name, code: readFileSync(resolve(at, name), "utf8") })),
      )
      .filter(({ code }) => /\bopens\(\w+\.id,/.test(code));
    expect(opening.length).toBeGreaterThan(3);
    for (const { name, code } of opening)
      expect(code, name).toMatch(/\b(?:textLinks|nextMethods)\(/);
  });
});
