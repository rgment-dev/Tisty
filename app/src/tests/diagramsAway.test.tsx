import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Kept } from "../api/pluginKeeping";
import { fill, t } from "../locales";
import { guideFiles } from "../plugins/calls/blocks/handed";
import { setOpen } from "../plugins/kept/opened";
import Composed from "../ui/Composed";
import Sheet from "../ui/Sheet";
import { askedFor, keptStopped } from "./carriedOpen";
import { diagramsOpen } from "./diagramsOpen";

const core = vi.hoisted(() => ({
  asked: [] as string[],
  drew: 0,
  installed: null as Kept | null,
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    core.asked.push(cmd);
    if (cmd === "plugins_listed")
      return Promise.resolve({ plugins: core.installed ? [core.installed.row] : [] });
    if (cmd === "plugin_kept") return Promise.resolve(core.installed);
    return Promise.resolve(null);
  },
  convertFileSrc: (path: string) => path,
}));
vi.mock("../ui/Page", () => ({ default: () => null }));
vi.mock("../plugins/running/pictures", async (real) => {
  const whole = await real<typeof import("../plugins/running/pictures")>();
  const { pictureKey } = await import("../plugins/kept/picture");
  return {
    ...whole,
    blockPictures: async (blocks: { language: string; source: string }[]) => {
      core.drew += blocks.length;
      return new Map(
        blocks.map((one) => [
          pictureKey(one),
          { svg: `<svg><text>${one.source}</text></svg>`, title: "Diagram", letters: 20 },
        ]),
      );
    },
  };
});

const NAME = "Acme Charts";
const drawer = () => keptStopped("acme-charts", { name: NAME, granted: [askedFor("ui.blocks")] });
const said = () => screen.queryByText(fill("pluginNotOpen", NAME));
const sheet = (value: string, file = "a.md") => (
  <Sheet onAside={() => {}} file={file} value={value} label="A" onWrite={() => {}} wholeable />
);
const WITH = "# A\n\n```mermaid\ngantt\n```\n";
const HTML =
  '<p>a</p><figure class="diagram"><pre><code class="language-mermaid">gantt</code></pre></figure>';

beforeEach(() => {
  core.asked = [];
  core.drew = 0;
  core.installed = drawer();
});
afterEach(() => {
  setOpen(null);
  guideFiles([]);
});

describe("a document with a diagram whose plugin is not open", () => {
  it("says so once over the document, what it shows meanwhile, and offers a way back", async () => {
    render(sheet(WITH));
    act(() => setOpen([]));

    await waitFor(() => expect(said()).toBeTruthy());
    expect(screen.getByRole("status").textContent).toContain(t("pluginStoppedWhy"));
    core.asked = [];
    await userEvent.click(screen.getByRole("button", { name: t("pluginTurnOn") }));
    await waitFor(() => expect(core.asked).toContain("plugin_turn_on"));
  });

  it("says nothing while another draws them, though not in every document", async () => {
    render(sheet(WITH));
    act(() => setOpen([{ ...diagramsOpen, id: "other", lentEverywhere: false }]));
    await act(async () => {});

    expect(said()).toBeNull();
    expect(core.asked).not.toContain("plugins_listed");
  });

  it("says nothing where no plugin that draws them is installed", async () => {
    core.installed = null;
    render(sheet(WITH));
    act(() => setOpen([]));
    await waitFor(() => expect(core.asked).toContain("plugins_listed"));
    await act(async () => {});

    expect(said()).toBeNull();
  });

  it("says nothing where the person turned the one installed off", async () => {
    core.installed = keptStopped("acme-charts", {
      name: NAME,
      turnedOff: true,
      granted: [askedFor("ui.blocks")],
    });
    render(sheet(WITH));
    act(() => setOpen([]));
    await waitFor(() => expect(core.asked).toContain("plugins_listed"));
    await act(async () => {});

    expect(said()).toBeNull();
  });

  it.each([
    ["the document has none", "# A\n\n```js\na\n```\n", "a.md", []],
    ["its plugin is open", WITH, "a.md", [diagramsOpen]],
    ["another plugin draws them", WITH, "a.md", [{ ...diagramsOpen, id: "acme" }]],
    ["it is Tisty's own guide, which Tisty draws", WITH, "guide.md", []],
  ])("says nothing where %s", async (_, value, file, open) => {
    guideFiles(["guide.md"]);
    render(sheet(value, file));
    act(() => setOpen(open));
    await act(async () => {});

    expect(said()).toBeNull();
  });
});

describe("a diagram among the words of a task", () => {
  const picture = () => document.querySelector("figure.plugin-block img");

  it("is the picture its plugin draws, asked for once however often the words are shown", async () => {
    setOpen([diagramsOpen]);
    const { unmount } = render(<Composed className="" html={HTML} />);
    await waitFor(() => expect(picture()?.getAttribute("alt")).toBe("Diagram, gantt"));
    unmount();

    render(<Composed className="" html={HTML} />);
    await waitFor(() => expect(picture()).not.toBeNull());
    expect(core.drew).toBe(1);
    expect(document.querySelector("iframe")).toBeNull();
  });

  it("is its code, with why and a way back, while the plugin is not open", async () => {
    setOpen([]);
    render(<Composed className="" html={HTML} />);

    await waitFor(() => expect(said()).toBeTruthy());
    expect(document.querySelector("figure.code code")?.textContent).toBe("gantt");
    expect(picture()).toBeNull();
  });
});
