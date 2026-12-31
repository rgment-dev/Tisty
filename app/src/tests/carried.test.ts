import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { typeIn } from "../front";
import { widens } from "../measureMenu";
import { carries, drawsDiagrams, useCarried } from "../plugins/calls/blocks/carried";
import { setOpen } from "../plugins/kept/opened";
import { diaryOpen, ideasOpen, openCarriers, sheetsOpen } from "./carriedOpen";
import { diagramsOpen } from "./diagramsOpen";

afterEach(() => setOpen(null));

describe("which documents an open plugin draws", () => {
  it("is the type of a sheet it declares, whatever the plugin is called", () => {
    const own = sheetsOpen("acme", "acme/log", { granted: ["ui.sheets"] });

    expect(carries([own], "acme/log")).toBe(true);
    expect(carries([own], "diary")).toBe(false);
    expect(carries([sheetsOpen("acme", "diary")], "diary")).toBe(true);
  });

  it("is none of them without the permission to draw sheets", () => {
    expect(carries([{ ...diaryOpen, granted: [] }], "diary")).toBe(false);
  });

  it("is opening until the plugins are known, then open or none", () => {
    const { result } = renderHook(() => useCarried("diary"));
    expect(result.current).toBe("opening");

    act(() => setOpen([ideasOpen]));
    expect(result.current).toBe("none");

    act(() => setOpen([diaryOpen]));
    expect(result.current).toBe("open");
  });
});

describe("whether the diagrams of a document are drawn", () => {
  it("takes an open plugin with a mermaid block it may draw", () => {
    expect(drawsDiagrams([diagramsOpen])).toBe(true);
    expect(drawsDiagrams([{ ...diagramsOpen, granted: [] }])).toBe(false);
    expect(drawsDiagrams([diaryOpen])).toBe(false);
  });
});

describe("the text width of the diary and the ideas", () => {
  it.each(["diary", "ideas"] as const)("widens %s only while no plugin draws it", (place) => {
    for (const open of [null, []]) {
      setOpen(open);
      expect(widens(place)).toBe(true);
    }
    openCarriers();
    expect(widens(place)).toBe(false);
  });

  it("never widens an agent's file", () => {
    setOpen([]);
    expect(widens("agents")).toBe(false);
  });
});

describe("the type of a plugin a body says it is", () => {
  it.each([
    ["---\nkind: acme/log\n---\n\nA", "acme/log"],
    ["---\nkind: Acme/Log\n---\n", "acme/log"],
    ["---\nkind: [zeta/b, acme/a]\n---\n", "acme/a"],
    ["---\nkind: diary\n---\n", undefined],
    ["# A\n\nkind: acme/log", undefined],
  ])("reads %j as %s", (body, kind) => {
    expect(typeIn(body)).toBe(kind);
  });

  it("is the first of all it says, on however many lines", () => {
    expect(typeIn("---\nkind: zeta/b\nkind: acme/a\n---\n")).toBe("acme/a");
  });
});
