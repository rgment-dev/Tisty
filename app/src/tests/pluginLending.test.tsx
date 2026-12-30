import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

const rust = vi.hoisted(() => ({
  lent: {} as Record<string, { to: string[]; keepsDiagrams?: boolean }>,
  asked: [] as string[][],
  fails: false,
  waits: null as null | Promise<void>,
}));

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn().mockResolvedValue({}),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
  pluginBlocksLent: async (files: string[]) => {
    rust.asked.push(files);
    await rust.waits;
    if (rust.fails) throw new Error("no");
    return { ...rust.lent };
  },
}));

const mounted: string[] = [];
const got: unknown[] = [];
vi.mock("../plugins/frame", async (original) => ({
  ...(await original<typeof import("../plugins/frame")>()),
  mountPlugin: (
    into: HTMLElement,
    plugin: { id: string },
    { methods }: { methods: Record<string, { run(args: unknown): Promise<unknown> }> },
  ) => {
    mounted.push(plugin.id);
    void methods["block.get"]?.run(null).then((said) => got.push(said));
    const frame = into.ownerDocument.createElement("iframe");
    into.append(frame);
    const stop = vi.fn();
    return { frame, bridge: { call: vi.fn(), stop, stopped: false }, stop };
  },
}));

import { pluginBlocks, pluginBlocksAgain } from "../plugins/blocks";
import { setOpen } from "../plugins/host";
import {
  ANSWERS_WITHIN_MS,
  LENDING_CHANGED,
  lentAnywhere,
  lentIn,
  useLending,
} from "../plugins/lending";
import { type Reaching, worn } from "../ui/dressing";

const drawing = (id: string, more: object = {}): OpenPlugin => ({
  id,
  name: id,
  granted: ["ui.blocks"],
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [{ language: id, title: id, entry: "b.html" }],
  },
  ...more,
});
const block = (language: string) => ({ language, title: language, entry: "b.html" });
const drawer = (...languages: string[]) =>
  drawing("diagrams", {
    lentEverywhere: true,
    contributes: { ...drawing("diagrams").contributes, blocks: languages.map(block) },
  });
const official = drawer("mmd");
const community = drawing("charts");

const ids = (plugins: readonly OpenPlugin[]) => plugins.map((one) => one.id);
const fence = (language: string) =>
  `<figure class="code"><pre><code class="language-${language}">secret ${language}</code></pre></figure>`;
const page = () => {
  const doc = document.implementation.createHTMLDocument("x");
  doc.body.innerHTML = `<article class="page">${fence("charts")}${fence("mmd")}</article>`;
  return doc;
};
const codes = (doc: Document) =>
  Array.from(doc.querySelectorAll("figure.code code"), (one) => one.textContent);

beforeEach(() => {
  rust.lent = {};
  rust.asked = [];
  rust.fails = false;
  rust.waits = null;
  mounted.length = 0;
  got.length = 0;
  setOpen([community, official]);
});
afterEach(() => {
  vi.useRealTimers();
  setOpen(null);
});

describe("whom the blocks of a document go to", () => {
  it("is asked once for all of them, and the one of the diagrams is in each", async () => {
    rust.lent = { open: { to: ["charts"] }, diary: { to: [] } };
    const to = await lentIn(["open", "diary"]);
    expect(rust.asked).toEqual([["open", "diary"]]);
    expect(ids(to("open"))).toEqual(["charts", "diagrams"]);
    expect(ids(to("diary"))).toEqual(["diagrams"]);
    expect(ids(to("nobody knows it"))).toEqual(["diagrams"]);
    expect(ids(to(undefined))).toEqual(["diagrams"]);
  });

  it("leaves the other blocks of the one that draws the diagrams to what Rust says", async () => {
    const both = drawer("mmd", "diagrams:own");
    setOpen([both]);
    rust.lent = { open: { to: ["diagrams"] }, hidden: { to: [] } };
    const to = await lentIn(["open", "hidden"]);
    const languages = (file: string) =>
      to(file).map((one) => one.contributes.blocks.map(({ language }) => language));
    expect(rust.asked).toEqual([["open", "hidden"]]);
    expect(languages("open")).toEqual([["mmd", "diagrams:own"]]);
    expect(languages("hidden")).toEqual([["mmd"]]);
    expect(to("hidden")[0]).toBe(lentAnywhere()[0]);
  });

  it("keeps the diagrams of a closed one from a plugin that does not draw them everywhere", async () => {
    const blocks = ["mermaid", "mmd", "csv"].map(block);
    const chosen = drawing("charts", { contributes: { ...community.contributes, blocks } });
    setOpen([chosen]);
    rust.lent = { open: { to: ["charts"] }, closed: { to: ["charts"], keepsDiagrams: true } };
    const to = await lentIn(["open", "closed"]);
    const languages = (file: string) =>
      to(file).flatMap((one) => one.contributes.blocks.map(({ language }) => language));
    expect(languages("open")).toEqual(["mermaid", "mmd", "csv"]);
    expect(languages("closed")).toEqual(["csv"]);
    expect(to("closed")[0]).toBe(to("closed")[0]);
  });

  it("leaves the one that draws them everywhere the diagrams of a closed one", async () => {
    rust.lent = { closed: { to: ["charts", "diagrams"], keepsDiagrams: true } };
    expect((await lentIn(["closed"]))("closed")).toEqual([community, official]);
  });

  it("is the one of the diagrams alone when the answer fails", async () => {
    rust.fails = true;
    rust.lent = { open: { to: ["charts"] } };
    expect(ids((await lentIn(["open"]))("open"))).toEqual(["diagrams"]);
    expect(ids(lentAnywhere())).toEqual(["diagrams"]);
  });

  it("is not asked with none but the one of the diagrams drawing blocks", async () => {
    setOpen([official, drawing("quiet", { granted: [] })]);
    expect(ids((await lentIn(["open"]))("open"))).toEqual(["diagrams"]);
    const { result } = renderHook(() => useLending("open"));
    await act(() => result.current.known());
    expect(rust.asked).toEqual([]);
  });
});

describe("a page shown", () => {
  it("asks once for its document, and is known before it is drawn", async () => {
    rust.lent = { open: { to: ["charts"] } };
    const { result, rerender } = renderHook(() => useLending("open"));
    expect(ids(result.current.plugins)).toEqual(["diagrams"]);
    await act(() => result.current.known());
    expect(ids(result.current.plugins)).toEqual(["charts", "diagrams"]);
    const same = result.current.plugins;
    rerender();
    expect(result.current.plugins).toBe(same);
    expect(rust.asked).toEqual([["open"]]);
  });

  it("asks nothing where it is of no document", async () => {
    const { result } = renderHook(() => useLending(undefined));
    await act(() => result.current.known());
    expect(rust.asked).toEqual([]);
    expect(ids(result.current.plugins)).toEqual(["diagrams"]);
  });

  it("asks again when something changes, and takes back what it lent", async () => {
    rust.lent = { open: { to: ["charts"] } };
    const { result } = renderHook(() => useLending("open"));
    await waitFor(() => expect(ids(result.current.plugins)).toEqual(["charts", "diagrams"]));
    rust.lent = { open: { to: [] } };
    act(() => void window.dispatchEvent(new Event(LENDING_CHANGED)));
    await waitFor(() => expect(ids(result.current.plugins)).toEqual(["diagrams"]));
    expect(rust.asked).toHaveLength(2);
  });

  it("lends nothing of the last document to the next one while Rust answers", async () => {
    rust.lent = { open: { to: ["charts"] }, diary: { to: [] } };
    const { result, rerender } = renderHook(({ file }) => useLending(file), {
      initialProps: { file: "open" },
    });
    await waitFor(() => expect(ids(result.current.plugins)).toEqual(["charts", "diagrams"]));
    rust.waits = new Promise(() => {});
    rerender({ file: "diary" });
    expect(ids(result.current.plugins)).toEqual(["diagrams"]);
  });

  it("waits no longer than its time for an answer that does not come", async () => {
    vi.useFakeTimers();
    rust.waits = new Promise(() => {});
    const { result } = renderHook(() => useLending("open"));
    const known = vi.fn();
    void result.current.known().then(known);
    await vi.advanceTimersByTimeAsync(ANSWERS_WITHIN_MS - 1);
    expect(known).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(known).toHaveBeenCalled();
    expect(ids(result.current.plugins)).toEqual(["diagrams"]);
  });
});

describe("the words of a block that is not lent", () => {
  const reach = (lent?: readonly OpenPlugin[]): Reaching => ({
    body: "",
    onDoc: () => {},
    ...(lent && { lent }),
  });

  it("stay as code and reach no frame, while the diagrams are drawn", async () => {
    for (const lent of [[official], undefined]) {
      mounted.length = 0;
      got.length = 0;
      const doc = page();
      worn(doc, () => true, reach(lent));
      await vi.waitFor(() => expect(mounted).toEqual(["diagrams"]));
      await Promise.resolve();
      expect(codes(doc)).toEqual(["secret charts"]);
      expect(JSON.stringify(got)).not.toContain("secret charts");
    }
  });

  it("come back as code when the document stops being lent, and the diagram stays as it was", () => {
    const doc = page();
    pluginBlocks(doc, [community, official]);
    const kept = doc.querySelector('[data-language="mmd"]');
    expect(codes(doc)).toEqual([]);
    pluginBlocksAgain(doc, [official]);
    expect(codes(doc)).toEqual(["secret charts"]);
    expect(doc.querySelector('[data-language="mmd"]')).toBe(kept);
    expect(mounted).toEqual(["charts", "diagrams"]);
  });
});
