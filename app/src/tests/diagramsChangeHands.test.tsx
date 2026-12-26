import { act, render, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("mermaid", () => ({
  default: {
    initialize: () => {},
    render: async (_: string, source: string) => ({
      svg: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><text>${source}</text></svg>`,
    }),
  },
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: async () => null,
  convertFileSrc: (path: string) => path,
}));
vi.mock("../plugins/frame", () => ({
  mountPlugin: (into: HTMLElement) => {
    const frame = into.ownerDocument.createElement("iframe");
    into.append(frame);
    return { frame, bridge: { call: vi.fn(), stop() {}, stopped: false }, stop() {} };
  },
}));

import { guideFences } from "../../scripts/guideFences";
import { setOpen } from "../plugins/host";
import { tellWent } from "../plugins/went";
import Page from "../ui/Page";

const official = {
  id: "diagrams",
  name: "Diagrams",
  granted: ["ui.blocks"],
  lentEverywhere: true,
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [{ language: "mermaid", title: "Diagram", entry: "b.html" }],
  },
} as unknown as OpenPlugin;

const draw = async (body: string) =>
  `<figure class="diagram" data-at="0-9"><pre><code class="language-mermaid">${body}</code></pre></figure>`;

const PIE = guideFences().find(({ name }) => name === "en-reference-3")?.source ?? "";

const shown = (tistys: boolean, body = "gantt") => (
  <Page
    file="a"
    body={body}
    draw={draw}
    label="x"
    zoom={1}
    tistys={tistys}
    onDoc={() => {}}
    onLanguage={() => {}}
  />
);

const loaded = async (container: HTMLElement) => {
  const frame = await waitFor(() => {
    const found = container.querySelector("iframe");
    expect(found?.srcdoc).toContain("<article");
    return found as HTMLIFrameElement;
  });
  const page = frame.contentDocument as Document;
  page.open();
  page.write(frame.srcdoc);
  page.close();
  act(() => void frame.dispatchEvent(new Event("load")));
  return page;
};

afterEach(() => {
  tellWent([]);
  setOpen(null);
});

const seenOn = (page: Document) => {
  const figure = page.querySelector("figure");
  return {
    kind: figure?.className,
    drawn: figure?.querySelector("svg text")?.textContent ?? null,
    language: page.querySelectorAll(".code-lang").length,
  };
};
const CODE = { kind: "code", drawn: null, language: 1 };

it("changes hands on the page in view: its plugin draws it, and without it the page shows its words", async () => {
  const page = await loaded(render(shown(false)).container);
  expect(seenOn(page)).toEqual(CODE);

  act(() => setOpen([]));
  expect(seenOn(page)).toEqual(CODE);

  act(() => setOpen([official]));
  expect(seenOn(page)).toMatchObject({ kind: "plugin-block", language: 0 });

  act(() => setOpen([]));
  await waitFor(() => expect(seenOn(page)).toEqual(CODE));

  act(() => {
    tellWent(["diagrams"]);
    setOpen([]);
  });
  expect(seenOn(page)).toEqual(CODE);
});

it("comes drawn in the help, with the plugin turned off too", async () => {
  // Read once here, so the wait below measures the page and not the first reading of the pictures.
  await import("../guide/drawn");
  tellWent(["diagrams"]);
  setOpen([]);
  const page = await loaded(render(shown(true, PIE)).container);

  await waitFor(() => expect(seenOn(page)).toMatchObject({ kind: "diagram drawn", language: 0 }));
  expect(page.querySelector("figure svg")?.textContent).toContain("Spending this month");
});

it("is code in the help when its words are not the ones that were drawn", async () => {
  setOpen([]);
  const page = await loaded(render(shown(true, `${PIE}  "Rent" : 9`)).container);
  expect(seenOn(page)).toEqual(CODE);
});
