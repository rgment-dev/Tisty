import { zoomOf } from "tisty-editor/read";
import type { Glance } from "../citing";
import { dressedAsWindow, framed } from "../ui/framed";
import { glanceBox } from "../ui/glancing";
import { darkNow } from "../ui/theming";

// Room round the box for its shadow, inside a frame that cuts what leaves it.
const ROOM = 24;
const WIDE = 360;
const TALL = 280;
const LEAST = 60;
const GAP = 6;
const MARGIN = 12;

/** Where the link is, as shares of its frame: from its left, and to its top and its bottom from the frame's top. */
export type Place = readonly [left: number, top: number, bottom: number];

interface Edges {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

const within = (one: Edges, other: Edges): Edges => ({
  left: Math.max(one.left, other.left),
  top: Math.max(one.top, other.top),
  right: Math.min(one.right, other.right),
  bottom: Math.min(one.bottom, other.bottom),
});

// Boxes and the window come back zoomed with the page's text, and the lengths set are zoomed again.
const unzoomed = ({ left, top, right, bottom }: Edges, zoom: number): Edges => ({
  left: left / zoom,
  top: top / zoom,
  right: right / zoom,
  bottom: bottom / zoom,
});

/** What of the frame is in sight: less what the window and whatever scrolls it cut. */
const inSight = (frame: HTMLIFrameElement): Edges => {
  const { clientWidth, clientHeight } = frame.ownerDocument.documentElement;
  let seen = within(frame.getBoundingClientRect(), {
    left: 0,
    top: 0,
    right: clientWidth,
    bottom: clientHeight,
  });
  for (let up = frame.parentElement; up && up !== up.ownerDocument.body; up = up.parentElement) {
    const { overflowX, overflowY } = getComputedStyle(up);
    if (/hidden|clip|auto|scroll/.test(overflowX + overflowY))
      seen = within(seen, up.getBoundingClientRect());
  }
  return seen;
};

const setAt = (one: HTMLElement, left: number, top: number) => {
  one.style.left = `${left}px`;
  one.style.top = `${top}px`;
};

/** What a link leads to, dressed as in a page of Tisty, under the link or over it, and never out of the frame. */
export const glanceDrawn = (frame: HTMLIFrameElement, said: Glance, [left, top, bottom]: Place) => {
  const page = frame.ownerDocument;
  const zoom = zoomOf(page);
  const at = unzoomed(frame.getBoundingClientRect(), zoom);
  const seen = unzoomed(inSight(frame), zoom);
  const wide = Math.min(WIDE, seen.right - seen.left - MARGIN * 2);
  const box = glanceBox(document.implementation.createHTMLDocument(""), said);
  box.style.cssText = `position:absolute;left:${ROOM}px;top:${ROOM}px;width:${wide}px;max-height:${TALL}px;box-sizing:border-box`;
  // Right after the frame and with no layer of its own, so whatever Tisty shows over the frame covers it too.
  const pane = page.createElement("div");
  pane.setAttribute("aria-hidden", "true");
  pane.style.cssText = `position:fixed;overflow:hidden;pointer-events:none;width:${seen.right - seen.left}px;height:${seen.bottom - seen.top}px`;
  setAt(pane, seen.left, seen.top);
  const held = page.createElement("iframe");
  held.setAttribute("sandbox", "allow-same-origin");
  held.referrerPolicy = "no-referrer";
  held.tabIndex = -1;
  held.style.cssText = `position:absolute;border:0;background:transparent;pointer-events:none;visibility:hidden;width:${wide + ROOM * 2}px;height:${TALL + ROOM * 2}px;color-scheme:${darkNow() ? "dark" : "light"}`;
  held.addEventListener("load", () => {
    const inner = held.contentDocument;
    const shown = inner?.querySelector<HTMLElement>(".glance");
    if (!inner || !shown) return;
    dressedAsWindow(inner);
    // Out of the sheet it came in, as a page of Tisty has it: over the sheet, and none of it.
    inner.body.replaceChildren(shown);
    for (const one of [inner.documentElement, inner.body]) one.style.background = "transparent";
    const under = at.top + bottom * (at.bottom - at.top) + GAP;
    const over = at.top + top * (at.bottom - at.top) - GAP;
    const below = seen.bottom - under - MARGIN;
    const above = over - seen.top - MARGIN;
    const goesUnder = below >= shown.offsetHeight || below >= above;
    const room = Math.max(below, goesUnder ? below : above);
    if (room < LEAST) return;
    shown.style.maxHeight = `${Math.min(TALL, room)}px`;
    const tall = Math.min(shown.offsetHeight, room);
    const far = Math.max(
      MARGIN,
      Math.min(at.left + left * (at.right - at.left), seen.right - wide - MARGIN) - seen.left,
    );
    setAt(held, far - ROOM, (goesUnder ? under : over - tall) - seen.top - ROOM);
    held.style.visibility = "visible";
  });
  held.srcdoc = framed(box.outerHTML);
  pane.append(held);
  frame.after(pane);
  // An ancestor that is moved or holds its own layout is what a fixed place counts from.
  const put = unzoomed(pane.getBoundingClientRect(), zoom);
  if (put.right > put.left) setAt(pane, seen.left * 2 - put.left, seen.top * 2 - put.top);
  return pane;
};
