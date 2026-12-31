import type { BlockDrawArgs } from "tisty-api";
import type { OpenPlugin } from "../../api/pluginOpened";
import { blocksOf } from "./offered";

export type BlockSource = Pick<BlockDrawArgs, "language" | "source">;

export const WEB_ACROSS = 740;
const LONGEST = 900_000;
// On its longest side: past what a sheet or a Word page shows, and what a canvas draws at twice its size.
const LARGEST = 2_000;
const COSTLIEST = 200_000;

const SVG = "http://www.w3.org/2000/svg";
const XLINK = "http://www.w3.org/1999/xlink";
const DECLARES = /<!(?:doctype|entity)/i;
// Half of a pair no address can carry, so an image made of it would stop the whole document from leaving.
const HALVED = /\p{Surrogate}/u;
const PIXELS = /^\s*(\d+(?:\.\d+)?)(?:px)?\s*$/;

export interface Picture {
  readonly svg: string;
  readonly title: string;
  readonly letters?: number;
  readonly whole?: boolean;
  readonly above?: number;
}

export type Pictured = {
  readonly plugin: OpenPlugin;
  readonly page: string;
  readonly title: string;
};

export const pictureKey = ({ language, source }: BlockSource): string => `${language}\n${source}`;

const pixels = (said: string | null): number => Number(PIXELS.exec(said ?? "")?.[1] ?? 0);

// The id a `use` names, as the engine reads it: trimmed and decoded.
const namedBy = (use: Element): string => {
  const said = (use.getAttribute("href") ?? use.getAttributeNS(XLINK, "href") ?? "").trim();
  try {
    return decodeURIComponent(said.slice(1));
  } catch {
    return said.slice(1);
  }
};

// What drawing it costs once each `use` stands for what it copies: copies of copies grow by powers, so a few
// lines would hang the window that draws them.
const costOf = (root: Element): number => {
  const known = new Map<string, number>();
  // Met again while it is being measured, it copies itself: it never ends.
  const measuring = new Set<string>();
  const worth = (to: string): number => {
    const held = known.get(to);
    if (held !== undefined) return held;
    if (measuring.has(to)) return Number.POSITIVE_INFINITY;
    const target = named.get(to);
    if (!target) return 0;
    measuring.add(to);
    const cost = of(target);
    measuring.delete(to);
    known.set(to, cost);
    return cost;
  };
  const of = (one: Element): number => {
    let cost = 1 + one.getElementsByTagName("*").length;
    const inside: Element[] = Array.from(one.getElementsByTagNameNS(SVG, "use"));
    if (one.localName === "use") inside.push(one);
    for (const use of inside) {
      cost += worth(namedBy(use));
      if (cost > COSTLIEST) return cost;
    }
    return cost;
  };
  // An id said twice is the first one's.
  const named = new Map<string, Element>();
  for (const one of [root, ...root.querySelectorAll("[id]")])
    if (one.id && !named.has(one.id)) named.set(one.id, one);
  return of(root);
};

// What the plugin answered, only as an image of a known size: its markup never enters a page of Tisty's.
export const pictured = (said: unknown, largest = LARGEST): string | null => {
  const svg = (said as { svg?: unknown } | null)?.svg;
  if (typeof svg !== "string" || svg.length > LONGEST) return null;
  if (DECLARES.test(svg) || HALVED.test(svg)) return null;
  const read = new DOMParser().parseFromString(svg, "image/svg+xml");
  const root = read.documentElement;
  if (root.localName !== "svg" || root.namespaceURI !== SVG) return null;
  if (read.getElementsByTagName("parsererror").length || costOf(root) > COSTLIEST) return null;
  const box = (root.getAttribute("viewBox") ?? "")
    .trim()
    .split(/[\s,]+/)
    .map(Number);
  const boxed = box.length === 4 && box.every(Number.isFinite) && box[2] > 0 && box[3] > 0;
  const wide = pixels(root.getAttribute("width")) || (boxed ? box[2] : 0);
  const high = pixels(root.getAttribute("height")) || (boxed ? box[3] : 0);
  if (!(wide > 0 && high > 0)) return null;
  if (!boxed) root.setAttribute("viewBox", `0 0 ${wide} ${high}`);
  const scale = Math.min(1, largest / Math.max(wide, high));
  root.setAttribute("width", String(wide * scale));
  root.setAttribute("height", String(high * scale));
  root.removeAttribute("style");
  return new XMLSerializer().serializeToString(root);
};

export const pages = (plugins: readonly OpenPlugin[]): Map<string, Pictured> =>
  new Map(
    blocksOf(plugins).flatMap(({ plugin, item }) =>
      item.picture
        ? [[item.language, { plugin, page: item.picture, title: item.title }] as const]
        : [],
    ),
  );
