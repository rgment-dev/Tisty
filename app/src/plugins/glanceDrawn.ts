import type { Glance } from "../citing";
import { dressedAsWindow, framed } from "../ui/framed";
import { glanceBox } from "../ui/glancing";
import { darkNow } from "../ui/theming";

// Room round the box for its shadow, inside a frame that cuts what leaves it.
const ROOM = 24;
const WIDE = 360;
const TALL = 280;
const GAP = 6;
const MARGIN = 12;

/** Where the link is, as shares of its frame: from its left, and to its top and its bottom from the frame's top. */
export type Place = readonly [left: number, top: number, bottom: number];

/** What a link leads to, dressed as in a page of Tisty, under the link or over it. */
export const glanceDrawn = (frame: HTMLIFrameElement, said: Glance, [left, top, bottom]: Place) => {
  const page = frame.ownerDocument;
  const box = glanceBox(document.implementation.createHTMLDocument(""), said);
  box.style.cssText = `position:absolute;left:${ROOM}px;top:${ROOM}px;width:${WIDE}px;max-height:${TALL}px;box-sizing:border-box`;
  const held = page.createElement("iframe");
  held.setAttribute("sandbox", "allow-same-origin");
  held.referrerPolicy = "no-referrer";
  held.tabIndex = -1;
  held.setAttribute("aria-hidden", "true");
  held.style.cssText = `position:fixed;z-index:60;border:0;background:transparent;pointer-events:none;visibility:hidden;width:${WIDE + ROOM * 2}px;height:${TALL + ROOM * 2}px;color-scheme:${darkNow() ? "dark" : "light"}`;
  held.addEventListener("load", () => {
    const inner = held.contentDocument;
    const shown = inner?.querySelector<HTMLElement>(".glance");
    if (!inner || !shown) return;
    dressedAsWindow(inner);
    // Out of the sheet it came in, as a page of Tisty has it: over the sheet, and none of it.
    inner.body.replaceChildren(shown);
    for (const one of [inner.documentElement, inner.body]) one.style.background = "transparent";
    const tall = shown.offsetHeight;
    const at = frame.getBoundingClientRect();
    const view = page.documentElement;
    const under = at.top + bottom * at.height + GAP;
    const over = at.top + top * at.height - tall - GAP;
    const fits = under + tall + MARGIN <= view.clientHeight;
    const room = view.clientWidth - WIDE - MARGIN;
    held.style.left = `${Math.max(MARGIN, Math.min(at.left + left * at.width, room)) - ROOM}px`;
    held.style.top = `${(fits ? under : Math.max(MARGIN, over)) - ROOM}px`;
    held.style.visibility = "visible";
  });
  held.srcdoc = framed(box.outerHTML);
  page.body.append(held);
  return held;
};
