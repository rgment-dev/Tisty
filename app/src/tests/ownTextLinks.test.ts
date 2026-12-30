import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginLink: vi.fn(),
  pluginSees: vi.fn(),
  pluginTextLink: vi.fn(),
}));
vi.mock("../api/app", () => ({ copied: vi.fn(), openLink: vi.fn() }));
vi.mock("../plugins/served", async (real) => ({
  ...(await real<typeof import("../plugins/served")>()),
  DOORS: {
    "texts.draw": { any: [], does: "reads" },
    "texts.openLink": { any: ["ui.open"], does: "asks" },
  },
}));
vi.mock("../plugins/asking", async (real) => ({
  ...(await real<typeof import("../plugins/asking")>()),
  askPerson: vi.fn(),
}));

import { openLink } from "../api/app";
import { pluginCall, pluginSees, pluginTextLink } from "../api/plugins";
import { askPerson } from "../plugins/asking";
import { oneGesture } from "../plugins/gesture";
import { reads as readsOf } from "../plugins/methods";
import { textLinks } from "../plugins/next";
import { type Found, setOpener, type Thing } from "../plugins/opening";
import { readsToDraw } from "../plugins/pictures";

const led = vi.mocked(pluginTextLink);
const asks = vi.mocked(askPerson);
const browsed = vi.mocked(openLink);
const reads = vi.mocked(pluginCall);
const opened = vi.fn();
const TALKER = { id: "talker", name: "Talker", provenance: "loose" } as unknown as OpenPlugin;
const ASKED = { text: "[a](b)", link: 0 };

const pressed = (press = true) => {
  const hand = oneGesture();
  if (press) hand.made();
  return textLinks(TALKER, hand, () => true)["texts.openLink"].run(ASKED);
};

beforeEach(() => {
  vi.clearAllMocks();
  reads.mockResolvedValue({});
  vi.mocked(pluginSees).mockResolvedValue({ by: {} } as never);
  asks.mockImplementation(async (_, act) => {
    await act([]);
    return [];
  });
  setOpener(
    (asked: Thing): Found => ({
      read: [asked.kind === "task" ? "tasks.get" : "docs.get", asked.id],
      open: () => opened(asked),
    }),
  );
});
afterEach(() => setOpener(null));

describe("a link of a text the plugin wrote", () => {
  it("shows the whole address, as the browser takes it, before it opens", async () => {
    led.mockResolvedValue("https://bücher.example/a?said=what she wrote");
    await expect(pressed()).rejects.toMatchObject({ code: "missing" });

    led.mockResolvedValue("https://bücher.example/a?said=secret");
    await expect(pressed()).resolves.toEqual({ answer: "done" });

    const address = "https://xn--bcher-kva.example/a?said=secret";
    expect(asks.mock.calls[0][0]).toMatchObject({ kind: "address", plugin: "Talker", address });
    expect(browsed).toHaveBeenCalledExactlyOnceWith(address);
  });

  it("opens nothing when the person says no", async () => {
    led.mockResolvedValue("https://a.example/x");
    asks.mockResolvedValue(null);
    await expect(pressed()).resolves.toEqual({ answer: "declined" });
    expect(browsed).not.toHaveBeenCalled();
  });

  it("asks and opens nothing without a press", async () => {
    led.mockResolvedValue("https://a.example/x");
    await expect(pressed(false)).rejects.toMatchObject({ code: "denied" });
    expect(led).not.toHaveBeenCalled();
    expect(asks).not.toHaveBeenCalled();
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
    expect(asks).not.toHaveBeenCalled();
  });

  it("says missing for what no page would open", async () => {
    led.mockResolvedValue("javascript:alert(1)");
    await expect(pressed()).rejects.toMatchObject({ code: "missing" });
    expect(asks).not.toHaveBeenCalled();
  });
});

describe("where a text of the plugin is drawn", () => {
  it("is everywhere but the page that draws a block, which could ask for itself without end", () => {
    expect(readsOf("talker")).toHaveProperty(["texts.draw"]);
    expect(readsToDraw("talker")).not.toHaveProperty(["texts.draw"]);
  });

  it("opens its links wherever a plugin opens anything", () => {
    const folder = resolve(process.cwd(), "src/plugins");
    const opening = readdirSync(folder)
      .filter((name) => /\.tsx?$/.test(name) && name !== "opening.ts")
      .map((name) => ({ name, code: readFileSync(resolve(folder, name), "utf8") }))
      .filter(({ code }) => /\bopens\(\w+\.id,/.test(code));
    expect(opening.length).toBeGreaterThan(3);
    for (const { name, code } of opening)
      expect(code, name).toMatch(/\b(?:textLinks|nextMethods)\(/);
  });
});
