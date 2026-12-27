import type { DocDrawn } from "tisty-api";
import { asCode, coloredAll, iconed, saidKinds } from "tisty-editor/read";
import { t } from "../locales";
import { pictureFigure } from "../ui/pictureFigure";
import { darkNow } from "../ui/theming";
import { languageOf } from "./blocks";
import { openPlugins } from "./host";
import { lentIn } from "./lending";
import { FILE, pixelsAt } from "./pictured";
import { blockPictures, pages, pictureKey, WEB_ACROSS } from "./pictures";

const LONGEST_PICTURE = 1_280;
// What the window adds to the 8 million characters Rust counts, so the answer always fits in the one it may give.
const MOST_ADDED = 8_000_000;
// Rust takes its part of the while a call may last; what is not drawn by then stays as its words or its code.
const DRAWN_WITHIN_MS = 10_000;

const FENCES = "figure.code > pre > code[class*='language-']";
const NEVER =
  "script, style, link, meta, base, iframe, object, embed, form, input, button, select, textarea, audio, video, source, template";
const DRAWN_HERE = /^data:image\//i;

type Room = { left: number };

const taken = (room: Room, size: number): boolean => {
  if (size > room.left) return false;
  room.left -= size;
  return true;
};

const before = async <T>(until: number, work: () => Promise<T>): Promise<T | null> => {
  const left = until - Date.now();
  if (left <= 0) return null;
  let late: ReturnType<typeof setTimeout> | undefined;
  const none = new Promise<null>((done) => {
    late = setTimeout(() => done(null), left);
  });
  return Promise.race([work().catch(() => null), none]).finally(() => clearTimeout(late));
};

const files = async (page: Document, room: Room, until: number) => {
  const known = new Map<string, ReturnType<typeof pixelsAt>>();
  for (const image of page.querySelectorAll("img")) {
    const file = image.getAttribute("src") ?? "";
    if (!FILE.test(file)) continue;
    const drawing = known.get(file) ?? before(until, () => pixelsAt(file, LONGEST_PICTURE));
    known.set(file, drawing);
    const drawn = await drawing;
    if (drawn && taken(room, drawn.made.length)) {
      image.setAttribute("src", drawn.made);
      image.setAttribute("width", String(drawn.wide));
      continue;
    }
    const words = page.createElement("span");
    words.textContent = image.getAttribute("alt") ?? "";
    image.replaceWith(words);
  }
};

const blocks = async (page: Document, id: string, room: Room, until: number) => {
  asCode(page);
  const fences = Array.from(page.querySelectorAll(FENCES), (code) => ({
    figure: code.closest("figure"),
    language: languageOf(code) ?? "",
    source: code.textContent ?? "",
  }));
  if (fences.length === 0) return;
  const lent = (await lentIn([id], openPlugins()))(id);
  const drawers = pages(lent);
  const asked = fences.filter(({ language, source }) => drawers.has(language) && source.trim());
  if (asked.length === 0) return;
  const left = until - Date.now();
  if (left <= 0) return;
  const pictures = await blockPictures(asked, WEB_ACROSS, lent, darkNow(), left);
  for (const { figure, language, source } of asked) {
    const picture = pictures.get(pictureKey({ language, source }));
    if (!figure || !picture || !taken(room, encodeURIComponent(picture.svg).length)) continue;
    pictureFigure(figure, picture);
  }
};

const leads = (name: string) =>
  name.startsWith("on") ||
  /^(?:id|data-at|href|xlink:href|srcset|srcdoc|action|formaction|contenteditable)$/.test(name);

// The last hand on it, whatever made it: nothing that leads out, runs or clashes with the page it goes to.
const swept = (page: Document) => {
  for (const one of page.querySelectorAll(NEVER)) one.remove();
  for (const one of page.body.querySelectorAll("*")) {
    for (const { name, value } of Array.from(one.attributes)) {
      const out =
        leads(name.toLowerCase()) ||
        (name === "src" && !(one.localName === "img" && DRAWN_HERE.test(value))) ||
        (name === "style" && /url\s*\(/i.test(value));
      if (out) one.removeAttribute(name);
    }
  }
};

// Without an address the browser takes a link for words, which no key reaches.
const reachable = (page: Document) => {
  for (const link of page.querySelectorAll("a[data-link]")) {
    link.setAttribute("role", "link");
    link.setAttribute("tabindex", "0");
  }
};

/** What Rust drew of a document's entries, with what only this window can draw: blocks, icons, code in colour. */
export async function entriesDrawn(said: DocDrawn, id: string): Promise<DocDrawn> {
  // A document that is never shown runs nothing and fetches nothing.
  const page = document.implementation.createHTMLDocument("");
  const held = said.items.map(({ entry, html }) => {
    const box = page.createElement("article");
    box.innerHTML = html;
    page.body.append(box);
    return { entry, box };
  });
  const room = { left: MOST_ADDED };
  const until = Date.now() + DRAWN_WITHIN_MS;
  saidKinds(page, (kind) => t(`said${kind}` as Parameters<typeof t>[0]));
  await files(page, room, until);
  await blocks(page, id, room, until);
  await iconed(page);
  await coloredAll(page).catch(() => undefined);
  swept(page);
  reachable(page);
  return { items: held.map(({ entry, box }) => ({ entry, html: box.innerHTML })), next: said.next };
}
