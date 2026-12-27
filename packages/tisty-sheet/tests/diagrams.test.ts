import { beforeEach, describe, expect, it } from "vitest";
import {
  asCode,
  asDiagrams,
  diagramShot,
  diagrams,
  type Pictures,
  readable,
} from "../src/diagrams";
import { source } from "./source";

const asked: [string, boolean][] = [];
const SLOW_MS = 5;

const PICTURES: Pictures = {
  has: (words) => !words.includes("unknown"),
  draw: async (words, dark) => {
    asked.push([words, dark]);
    await new Promise((done) => setTimeout(done, dark ? SLOW_MS : 0));
    if (words.includes("broken")) return null;
    return `<svg id="tisty-diagram-1" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><marker id="tisty-diagram-1-end"></marker><path marker-end="url(#tisty-diagram-1-end)"></path><text>${words}</text></svg>`;
  },
};

const sheet = (...sources: string[]) => {
  document.body.innerHTML = `<article class="page">${sources
    .map(
      (one, at) =>
        `<figure class="diagram" data-at="${at}-${at + 1}"><pre><code class="language-mermaid">${one}</code></pre></figure>`,
    )
    .join("")}</article>`;
  return document;
};

beforeEach(() => {
  asked.length = 0;
});

describe("a diagram that comes drawn", () => {
  const figureOf = (page: ParentNode) => page.querySelector("figure.diagram") as Element;

  it("takes the place of its words", async () => {
    const page = sheet("journey; Rina-->Walk");
    await diagrams(page, false, () => true, PICTURES);
    expect(figureOf(page).className).toBe("diagram drawn");
    expect(figureOf(page).querySelector(".diagram-sheet svg text")?.textContent).toBe(
      "journey; Rina-->Walk",
    );
    expect(figureOf(page).querySelector("pre")).toBeNull();
  });

  it("changes with the look, and is not asked for again in the one it has", async () => {
    const page = sheet("Day");
    await diagrams(page, false, () => true, PICTURES);
    await diagrams(page, false, () => true, PICTURES);
    await diagrams(page, true, () => true, PICTURES);
    expect(figureOf(page).getAttribute("data-theme")).toBe("dark");
    expect(asked).toEqual([
      ["Day", false],
      ["Day", true],
    ]);
  });

  it("stays as its words when its picture does not come", async () => {
    const page = sheet("broken");
    await diagrams(page, false, () => true, PICTURES);
    expect(figureOf(page).classList.contains("unreadable")).toBe(true);
    expect(figureOf(page).querySelector("pre code")?.textContent).toBe("broken");
  });

  it("is left alone when the page it was asked for is gone", async () => {
    const page = sheet("Gone");
    await diagrams(page, false, () => false, PICTURES);
    expect(page.querySelector("figure.diagram.drawn")).toBeNull();
  });

  it("keeps the look last asked for when an older picture lands late", async () => {
    const page = sheet("Late");
    await diagrams(page, false, () => true, PICTURES);
    const dark = diagrams(page, true, () => true, PICTURES);
    await diagrams(page, false, () => true, PICTURES);
    await dark;
    expect(figureOf(page).getAttribute("data-theme")).toBe("light");
  });

  it("names its markers apart when the same picture is placed twice", async () => {
    const page = sheet("Twice", "Twice");
    await diagrams(page, false, () => true, PICTURES);
    const [first, second] = [...page.querySelectorAll("figure.diagram")].map((figure) => ({
      marker: figure.querySelector("marker")?.id,
      line: figure.querySelector("path")?.getAttribute("marker-end"),
    }));
    expect(first.marker).not.toBe(second.marker);
    expect(first.line).toBe(`url(#${first.marker})`);
    expect(second.line).toBe(`url(#${second.marker})`);
  });

  it("shows large on the dark sheet it was drawn for", async () => {
    const page = sheet("Owl");
    await diagrams(page, true, () => true, PICTURES);
    const shot = decodeURIComponent(diagramShot(figureOf(page)) ?? "");
    expect(shot).toContain("<rect");
    expect(shot).toContain("Owl");
  });
});

describe("the width a drawing is read at", () => {
  it("replaces a style and rounds to two places", () => {
    expect(readable('<svg style="max-width: 5px;" viewBox="0 0 100 50"><g/></svg>', 3)).toBe(
      '<svg style="--diagram-wide:33.33em" viewBox="0 0 100 50"><g/></svg>',
    );
  });

  it("is left as it is without a width to read", () => {
    const noBox = '<svg style="max-width: 5px;"><g/></svg>';
    const empty = '<svg viewBox="0 0 0 40"><g/></svg>';
    const text = 'text <svg viewBox="0 0 100 50"></svg>';
    expect(readable(noBox, 13)).toBe(noBox);
    expect(readable(empty, 13)).toBe(empty);
    expect(readable(text, 13)).toBe(text);
  });
});

describe("the sheet's style for a diagram", () => {
  const css = source("diagrams.css");
  const rule = (selector: string, from = css) => {
    const at = from.indexOf(`${selector} {`);
    return at < 0 ? "" : from.slice(at, from.indexOf("}", at));
  };
  const at = css.lastIndexOf("@media print");
  const end = css.indexOf("\n}\n", at) + 3;
  const print = css.slice(at, end);
  const plain = css.slice(0, at) + css.slice(end);

  it("lets a drawing keep its width, and the sheet scroll what does not fit", () => {
    expect(rule("figure.diagram .diagram-sheet > svg", plain)).toMatch(
      /width:\s*var\(--diagram-wide/,
    );
    expect(rule("figure.diagram .diagram-sheet > svg", plain)).toMatch(/max-width:\s*none/);
    expect(rule("figure.diagram .diagram-sheet", plain)).toMatch(/overflow-x:\s*auto/);
  });

  it("fits a fixed-canvas chart to a narrower column, while a flowchart or sequence keeps its width", () => {
    const fit = plain
      .split("}")
      .find((block) => block.includes("svg:is(") && /max-width:\s*100%/.test(block));
    expect(fit).toBeDefined();
    for (const kind of ["gantt", "xychart", "radar", "sankey", "pie", "quadrantChart"]) {
      expect(fit).toContain(`[aria-roledescription="${kind}"]`);
    }
    for (const kind of ["flowchart", "sequence", "timeline", "kanban"]) {
      expect(fit).not.toContain(kind);
    }
  });

  it("lets only a plugin's drawing that stands on the document's page reach into its margin", () => {
    expect(source("lively.css")).toMatch(
      /html\.lively:not\(\.tall\):not\(\.sheeted\):not\(\.agent\)\s+\.page\s+> figure\.plugin-block\.drawn\[style\*="--drawing-wide"\] \{\s+margin-inline:/,
    );
  });

  it("fits a drawing to the paper when printed", () => {
    expect(rule("figure.diagram .diagram-sheet > svg", print)).toMatch(/max-width:\s*100%/);
    expect(rule("figure.diagram .diagram-sheet", print)).toMatch(/overflow:\s*visible/);
  });
});

describe("a diagram left as code", () => {
  const figure = () => document.querySelector("figure") as HTMLElement;

  it("is drawn again from the same words once there is somebody to draw it", async () => {
    const page = sheet("graph TD");
    await diagrams(page, false, () => true, PICTURES);
    asCode(page);
    figure().insertAdjacentHTML("beforeend", '<button class="code-lang">mermaid</button>');
    expect([figure().className, figure().querySelector("svg")]).toEqual(["code", null]);

    asDiagrams(page);
    await diagrams(page, false, () => true, PICTURES);

    expect(figure().className).toBe("diagram drawn");
    expect(figure().querySelector("svg")).not.toBeNull();
    expect(figure().querySelector(".code-lang")).toBeNull();
  });

  it("is never a block of code that only names the language", () => {
    document.body.innerHTML =
      '<figure class="code"><pre><code class="language-mermaid">gr</code></pre></figure>';
    asDiagrams(document);
    expect(figure().className).toBe("code");
  });

  it("leaves alone those with a picture", () => {
    const page = sheet("Known", "unknown");
    asCode(page, PICTURES);
    expect([...page.querySelectorAll("figure")].map((one) => one.className)).toEqual([
      "diagram",
      "code",
    ]);
  });
});
