const PENDING = "figure.diagram > pre > code";

let placings = 0;
const sources = new WeakMap<Element, string>();
const wanted = new WeakMap<Element, boolean>();
const fences = new WeakMap<Element, Element>();
const leftAsCode = new WeakSet<Element>();

// What a figure was drawn from; before its drawing lands, the code the page carries.
export const sourceOf = (figure: Element): string =>
  sources.get(figure) ?? figure.querySelector("pre > code")?.textContent ?? "";

/** Puts back the code a diagram was drawn from, so another may draw it. */
export const undrawn = (figure: Element) => {
  const code = fences.get(figure);
  const pre = figure.ownerDocument.createElement("pre");
  if (!code || figure.querySelector("pre > code")) return;
  code.textContent = sourceOf(figure);
  pre.append(code);
  figure.replaceChildren(pre);
  figure.classList.remove("drawn", "unreadable");
  figure.removeAttribute("data-theme");
};

/** Diagrams that come drawn already: which words have a picture, and the picture of them. */
export type Pictures = {
  readonly has: (source: string) => boolean;
  readonly draw: (source: string, dark: boolean) => Promise<string | null>;
};

// A fence nobody draws is a code block like any other, with its buttons.
export const asCode = (within: ParentNode, pictures?: Pictures) => {
  for (const figure of within.querySelectorAll("figure.diagram")) {
    if (pictures?.has(sourceOf(figure))) continue;
    undrawn(figure);
    figure.classList.remove("diagram", "drawn", "unreadable");
    figure.classList.add("code");
    leftAsCode.add(figure);
  }
};

/** Takes back what `asCode` left as code, for when there is somebody to draw it again. */
export const asDiagrams = (within: ParentNode) => {
  for (const figure of within.querySelectorAll("figure.code")) {
    const code = figure.querySelector(":scope > pre > code");
    if (!code || !leftAsCode.delete(figure)) continue;
    code.textContent = code.textContent ?? "";
    figure.classList.replace("code", "diagram");
    for (const button of figure.querySelectorAll(":scope > .code-lang")) button.remove();
  }
};

// A drawing is never shrunk to its room, so its words read as the page's; what does not fit scrolls.
export const readable = (svg: string, words: number): string => {
  const opening = svg.match(/^<svg\b[^>]*>/)?.[0];
  if (!opening) return svg;
  const wide = Number(opening.match(/\bviewBox="[-+\d.eE]+[\s,]+[-+\d.eE]+[\s,]+([+\d.eE]+)/)?.[1]);
  if (!(wide > 0)) return svg;
  const em = Math.round((wide / words) * 100) / 100;
  const own = opening
    .replace(/\sstyle="[^"]*"/, "")
    .replace(/^<svg\b/, `<svg style="--diagram-wide:${em}em"`);
  return own + svg.slice(opening.length);
};

const placed = (figure: Element, svg: string, dark: boolean) => {
  const sheet = figure.ownerDocument.createElement("div");
  sheet.className = "diagram-sheet";
  placings += 1;
  // One drawing placed twice would share its markers' names, and a line reaches the first in the page, even a hidden one.
  sheet.innerHTML = svg.replace(/tisty-diagram-\d+/g, `$&-${placings}`);
  figure.replaceChildren(sheet);
  figure.classList.add("drawn");
  figure.classList.remove("unreadable");
  figure.setAttribute("data-theme", dark ? "dark" : "light");
};

/** Puts in a page the pictures its diagrams come with, in the look asked for. */
export const diagrams = (
  within: ParentNode,
  dark: boolean,
  live: () => boolean,
  pictures: Pictures,
): Promise<void> => {
  const waiting: Promise<void>[] = [];
  const asked = new Set<Element>();
  for (const code of within.querySelectorAll(PENDING)) {
    const figure = code.closest("figure.diagram");
    if (!figure) continue;
    sources.set(figure, code.textContent ?? "");
    fences.set(figure, code);
    asked.add(figure);
  }
  for (const figure of within.querySelectorAll("figure.diagram.drawn")) asked.add(figure);
  for (const figure of asked) {
    const source = sources.get(figure);
    if (source === undefined) continue;
    wanted.set(figure, dark);
    if (figure.getAttribute("data-theme") === (dark ? "dark" : "light")) continue;
    // Only the look last asked for lands, so a slow drawing never paints over a newer one.
    const still = () => live() && figure.isConnected && wanted.get(figure) === dark;
    waiting.push(
      pictures.draw(source, dark).then((svg) => {
        if (!still()) return;
        if (svg === null) figure.classList.add("unreadable");
        else placed(figure, svg, dark);
      }),
    );
  }
  return Promise.all(waiting).then(() => {});
};

// The viewer lays a picture on white, so a dark drawing brings the dark sheet it was drawn for.
export const diagramShot = (figure: Element): string | null => {
  const svg = figure.querySelector("svg");
  if (!svg) return null;
  if (figure.getAttribute("data-theme") !== "dark")
    return `data:image/svg+xml,${encodeURIComponent(svg.outerHTML)}`;
  const box = svg.viewBox?.baseVal;
  const size = box?.width ? { wide: box.width, tall: box.height } : { wide: 800, tall: 600 };
  const ground = getComputedStyle(figure).getPropertyValue("--tisty-sheet").trim() || "#232326";
  const shot = svg.cloneNode(true) as SVGSVGElement;
  shot.setAttribute("width", String(size.wide));
  shot.setAttribute("height", String(size.tall));
  const under = shot.ownerDocument.createElementNS("http://www.w3.org/2000/svg", "rect");
  for (const [name, value] of [
    ["x", box?.x ?? 0],
    ["y", box?.y ?? 0],
    ["width", size.wide],
    ["height", size.tall],
  ] as const)
    under.setAttribute(name, String(value));
  under.setAttribute("fill", ground);
  shot.prepend(under);
  return `data:image/svg+xml,${encodeURIComponent(shot.outerHTML)}`;
};
