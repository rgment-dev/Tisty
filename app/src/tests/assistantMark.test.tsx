import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setOpen } from "../plugins/kept/opened";
import { tellWent } from "../plugins/running/went";
import { AssistantMark, FolderMark, levelOf } from "../ui/AssistantMark";
import Glyph from "../ui/Glyph";
import { keeperPlugin } from "./agentsHosted";

const folder = (name: string, parent: string | null, icon: string | null = null) => ({
  name,
  parent,
  icon,
});

const ASSISTANTS = ["claude", "codex", "copilot", "gemini", "cursor", "dsh"];

const glyphOf = (name: string) => {
  const { container, unmount } = render(<Glyph name={name} />);
  const said = container.querySelector("svg.glyph")?.innerHTML ?? "";
  unmount();
  return said;
};

const drawn = (id: string) => {
  const { container, unmount } = render(<AssistantMark id={id} />);
  const said = container.querySelector("svg.glyph")?.innerHTML ?? "";
  unmount();
  return said;
};

describe("which assistant a folder in Agents stands for", () => {
  it("reads it from the folder's name right under Agents, as the core files it", () => {
    expect(levelOf(folder("Global", "agents"), "agents")).toBe("global");
    expect(levelOf(folder("Claude", "agents"), "agents")).toBe("claude");
    expect(levelOf(folder("Codex", "agents"), "agents")).toBe("codex");
    expect(levelOf(folder("Copilot", "agents"), "agents")).toBe("copilot");
    expect(levelOf(folder("Gemini", "agents"), "agents")).toBe("gemini");
    expect(levelOf(folder("Cursor", "agents"), "agents")).toBe("cursor");
    expect(levelOf(folder("DeepSeek Harness", "agents"), "agents")).toBe("dsh");
  });

  it("leaves every other folder alone, and one the person gave an icon of their own", () => {
    expect(levelOf(folder("claude", "agents"), "agents")).toBeNull();
    expect(levelOf(folder("Notas", "agents"), "agents")).toBeNull();
    expect(levelOf(folder("Claude", "personal"), "agents")).toBeNull();
    expect(levelOf(folder("Claude", "agents", "star"), "agents")).toBeNull();
    expect(levelOf(folder("Claude", null), null)).toBeNull();
  });
});

describe("an assistant's mark", () => {
  it("gives each assistant a glyph of the app's own set, none like another's", () => {
    const glyphs = ASSISTANTS.map(drawn);
    for (const one of glyphs) expect(one).not.toBe("");
    expect(new Set(glyphs).size).toBe(ASSISTANTS.length);
  });

  it("borrows no logo: only plain outline glyphs, never a filled shape", () => {
    for (const id of ASSISTANTS) {
      const { container, unmount } = render(<AssistantMark id={id} />);
      expect(container.querySelector(".solid")).toBeNull();
      expect(container.querySelector("svg.glyph")?.getAttribute("viewBox")).toBe("0 0 24 24");
      unmount();
    }
  });

  it("tints each assistant in a hue of its own, Global in blue, none of Agents' coral, the diagrams' purple or Ideas' pink", () => {
    const inks = [...ASSISTANTS, "global"].map((id) => {
      const { container, unmount } = render(<AssistantMark id={id} />);
      const ink = container
        .querySelector(`[data-mark="${id}"]`)
        ?.className.match(/text-hue-\w+/)?.[0];
      unmount();
      return ink;
    });
    expect(inks).toEqual([
      "text-hue-orange",
      "text-hue-teal",
      "text-hue-indigo",
      "text-hue-green",
      "text-hue-brown",
      "text-hue-gray",
      "text-hue-blue",
    ]);
    const { container } = render(<AssistantMark id="global" />);
    expect(container.querySelector("svg.glyph")?.innerHTML).toBe(glyphOf("globe-earth"));
  });

  it("is Copilot's whatever its home or distro, and keeps the id it was given", () => {
    for (const id of ["copilot@work", "wsl:Ubuntu:copilot", "wsl:Ubuntu:copilot@work"]) {
      expect(drawn(id), id).toBe(drawn("copilot"));
      const { container, unmount } = render(<AssistantMark id={id} />);
      const mark = container.querySelector(`[data-mark="${id}"]`);
      expect(mark?.className).toContain("text-hue-indigo");
      unmount();
    }
    expect(drawn("wsl:Ubuntu:codex")).toBe(drawn("codex"));
    expect(drawn("wsl:Ubuntu:windsurf@work")).toBe(glyphOf("terminal"));
  });

  it("falls back to the terminal for an assistant it does not know yet", () => {
    expect(drawn("windsurf")).toBe(glyphOf("terminal"));
  });
});

describe("a folder's mark", () => {
  afterEach(() => {
    cleanup();
    setOpen(null);
    tellWent([]);
  });

  const markOf = (one: ReturnType<typeof folder>) => {
    const { container, unmount } = render(<FolderMark folder={one} root="agents" />);
    const assistant = container.querySelector("[data-mark]")?.getAttribute("data-mark") ?? null;
    const glyph = container.querySelector("svg.glyph")?.innerHTML;
    unmount();
    return { assistant, glyph };
  };

  it("is the assistant's for a folder in Agents and the folder's own anywhere else", () => {
    setOpen([keeperPlugin()]);

    expect(markOf(folder("Claude", "agents")).assistant).toBe("claude");
    expect(markOf(folder("Claude", "work"))).toEqual({
      assistant: null,
      glyph: glyphOf("folder"),
    });
  });

  it.each([
    ["no plugin was ever installed", [], []],
    ["the person turned it off", [], ["agents" as const]],
  ])("is the folder's own icon or the plain folder where %s", (_, plugins, went) => {
    setOpen(plugins);
    tellWent(went);

    expect(markOf(folder("Claude", "agents"))).toEqual({
      assistant: null,
      glyph: glyphOf("folder"),
    });
    expect(markOf(folder("Codex", "agents", "star"))).toEqual({
      assistant: null,
      glyph: glyphOf("star"),
    });
  });
});
