import type { DocDrawn } from "tisty-api";
import { asCode, coloredAll, iconed, pinned, saidKinds } from "tisty-editor/read";
import type { OpenPlugin } from "../api/pluginOpened";
import { locale, t } from "../locales";
import { pictureFigure } from "../ui/pictureFigure";
import { darkNow } from "../ui/theming";
import { lentAnywhere, lentIn } from "./calls/blocks/lending";
import { entriesCarded } from "./calls/documents/entriesCarded";
import { languageOf } from "./kept/block";
import { glanceTicket } from "./kept/glanceTickets";
import { openPlugins } from "./kept/opened";
import { pages, pictureKey, WEB_ACROSS } from "./kept/picture";
import type { TextDrawn } from "./kept/types";
import { blockPictures } from "./running/pictures";

// What the window adds to the 8 million characters Rust counts, so the answer always fits in the one it may give.
const MOST_ADDED = 8_000_000;
// Rust takes its part of the while a call may last; what is not drawn by then stays as its words or its code.
const DRAWN_WITHIN_MS = 10_000;

const FENCES = "figure.code > pre > code[class*='language-']";
const NEVER =
  "script, style, link, meta, base, object, embed, form, input, button, select, textarea, source, template, set, animate, animateTransform, animateMotion";
const DRAWN_HERE = /^data:image\//i;
const PLAYED = "audio, video";
const PLAYERS = `${PLAYED}, iframe`;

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

type Lenders = () => Promise<readonly OpenPlugin[]> | readonly OpenPlugin[];

const blocks = async (page: Document, lenders: Lenders, room: Room, until: number) => {
  asCode(page);
  const fences = Array.from(page.querySelectorAll(FENCES), (code) => ({
    figure: code.closest("figure"),
    language: languageOf(code) ?? "",
    source: code.textContent ?? "",
  }));
  if (fences.length === 0) return;
  const lent = await lenders();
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
  /^(?:id|data-at|data-to|data-file|data-widget|data-glance|href|xlink:href|srcset|srcdoc|action|formaction|contenteditable)$/.test(
    name,
  );

const PLAYS = /^\/@media\/[a-z0-9-]+\/[\w-]+$/;
const FRAMED = /^\/([a-z0-9-]+)\/@player\/[\w-]+$/;

// CSS says an address in url() or between quotes, and may spell either with escapes.
const FETCHES = /url\s*\(|["'\\]/i;

const shows = (one: Element, src: string, plugin: string) => {
  if (one.localName === "iframe") return FRAMED.exec(src)?.[1] === plugin;
  if (one.localName === "img") return DRAWN_HERE.test(src) || PLAYS.test(src);
  return one.matches(PLAYED) && PLAYS.test(src);
};

// The last hand on it, whatever made it: nothing that leads out, runs or clashes with the page it goes to.
const swept = (page: Document, plugin: string) => {
  for (const one of page.querySelectorAll(NEVER)) one.remove();
  for (const one of page.querySelectorAll("iframe"))
    if (!shows(one, one.getAttribute("src") ?? "", plugin)) one.remove();
  for (const one of page.body.querySelectorAll("*")) {
    for (const { name, value } of Array.from(one.attributes)) {
      const out =
        leads(name.toLowerCase()) ||
        (name === "src" && !shows(one, value, plugin)) ||
        (name === "style" && FETCHES.test(value));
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

const boxed = (page: Document, html: string) => {
  const box = page.createElement("article");
  box.innerHTML = html;
  page.body.append(box);
  return box;
};

const pins = (box: Element, name: string) =>
  pinned(box, locale(), `pin-${name}`.replace(/[^\w-]/g, "-"));

/** What only this window can draw: blocks, icons, code in colour. `brings` puts in what the words name, for who may see it. */
const finished = async (page: Document, lenders: Lenders, brings?: () => Promise<void>) => {
  const room = { left: MOST_ADDED };
  const until = Date.now() + DRAWN_WITHIN_MS;
  saidKinds(page, (kind) => t(`said${kind}` as Parameters<typeof t>[0]));
  for (const one of page.querySelectorAll(PLAYERS)) one.remove();
  if (brings) await before(until, brings);
  await blocks(page, lenders, room, until);
  await iconed(page);
  await coloredAll(page).catch(() => undefined);
};

// A document that is never shown runs nothing and fetches nothing.
const unseen = () => document.implementation.createHTMLDocument("");

/** What Rust drew of a document's entries, with what only this window can draw. */
export async function entriesDrawn(said: DocDrawn, id: string, plugin: string): Promise<DocDrawn> {
  const page = unseen();
  const held = said.items.map(({ entry, html }) => ({ entry, box: boxed(page, html) }));
  const lenders = async () => (await lentIn([id], openPlugins()))(id);
  await finished(page, lenders, () => entriesCarded(page, plugin));
  const cited = Array.from(page.querySelectorAll("a[data-link][data-to]"), (link) => ({
    link,
    ticket: glanceTicket(plugin, id, link.getAttribute("data-to") ?? ""),
  }));
  swept(page, plugin);
  reachable(page);
  for (const { link, ticket } of cited) if (ticket) link.setAttribute("data-glance", ticket);
  // Once swept, which takes every id: these are the pins' own, the same each time, so an entry nobody touched is drawn the same.
  for (const { entry, box } of held) pins(box, `${id}-${entry}`);
  return { ...said, items: held.map(({ entry, box }) => ({ entry, html: box.innerHTML })) };
}

// Two texts of one page must not share the ids of their pins, and the same one is drawn the same each time.
const named = (text: string) => {
  let sum = 0;
  for (let at = 0; at < text.length; at += 1) sum = (Math.imul(sum, 31) + text.charCodeAt(at)) | 0;
  return `text-${(sum >>> 0).toString(36)}`;
};

/**
 * What Rust drew of a text of the plugin's own. Nothing its words name is looked for: the plugin may have written the
 * name to learn what is there, so no file is lent or weighed and no link is given a preview.
 */
export async function textDrawn(
  { html }: TextDrawn,
  text: string,
  plugin: string,
): Promise<TextDrawn> {
  const page = unseen();
  const box = boxed(page, html);
  await finished(page, lentAnywhere);
  swept(page, plugin);
  reachable(page);
  pins(box, named(text));
  return { html: box.innerHTML };
}
