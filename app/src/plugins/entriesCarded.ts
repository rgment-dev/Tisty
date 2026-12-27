import { ending, fileCard, glyph, KINDS, kept, piece, playedAs, weighed } from "tisty-editor/read";
import { type Lent, pluginMedia } from "../api/plugins";
import { weighs } from "../core";
import { t, type Word } from "../locales";
import { filmSize, type Size } from "./filmSize";
import { lendsPlayer } from "./players";

const alone = (link: Element): boolean => {
  const held = link.parentElement;
  return (
    held?.tagName === "P" &&
    held.children.length === 1 &&
    (held.textContent ?? "").trim() === (link.textContent ?? "").trim()
  );
};

const labelled = (kind: string): string => {
  const word = KINDS[kind];
  return word ? t(word as Word) : kind.toUpperCase();
};

const linked = (from: Element, card: HTMLElement) =>
  card.setAttribute("data-link", from.getAttribute("data-link") ?? "");

async function filed(page: Document, link: Element, at: string) {
  const kind = ending(at);
  const said = labelled(kind);
  const inWords = !alone(link);
  const name = link.textContent ?? "";
  // Drawn from a picture's place, as the page of a document does.
  const place = page.createElement("img");
  if (inWords) link.replaceWith(place);
  else link.parentElement?.replaceChildren(place);
  const { card, meta, kindIs } = fileCard(page, place, kind, name, said);
  linked(link, card);
  if (!meta || !kindIs) return;
  meta.append(piece(page, "card-go", "›"));
  const bytes = await weighs(at).catch(() => null);
  if (bytes !== null) kindIs.textContent = `${said} · ${weighed(bytes)}`;
}

type Playable = "audio" | "video";

const inPlace = (page: Document, as: Playable, name: string): Element => {
  const player = page.createElement(as);
  player.className = "media-player";
  player.setAttribute("controls", "");
  player.setAttribute("preload", as === "video" ? "metadata" : "none");
  player.setAttribute("aria-label", name);
  return player;
};

// Said on the frame itself, whatever styles the plugin carries: a frame takes no size from what it holds.
const sized = ([wide, tall]: Size) =>
  `;aspect-ratio:${wide}/${tall};width:min(${wide}px,calc(28rem*${wide}/${tall}));max-width:100%;height:auto`;

const inFrame = async (page: Document, as: Playable, name: string, at: string) => {
  const size = as === "video" ? await filmSize(at) : undefined;
  if (size === null) return null;
  const player = page.createElement("iframe");
  player.className = "media-player";
  player.setAttribute("title", name);
  player.setAttribute("loading", "lazy");
  player.setAttribute("style", `border:0${size ? sized(size) : ""}`);
  return player;
};

async function played(page: Document, link: Element, as: Playable, at: string, lent: Lent) {
  const name = link.textContent ?? "";
  const box = page.createElement("span");
  box.className = `media is-${as}`;
  const player = lent.framed ? await inFrame(page, as, name, at) : inPlace(page, as, name);
  if (!player) return filed(page, link, at);
  player.setAttribute("src", lent.src);
  const said = piece(page, "media-name", name);
  if (as === "video") box.append(player, said);
  else box.append(said, player);
  link.replaceWith(box);
}

function widget(page: Document, figure: Element) {
  const card = page.createElement("a");
  card.className = "doc-card is-file";
  card.setAttribute("data-link", figure.getAttribute("data-widget") ?? "");
  const tile = piece(page, "card-tile");
  tile.append(glyph(page, "code"));
  const kind = t("viewWidgetTitle");
  const meta = piece(page, "card-meta");
  meta.append(piece(page, "kind", kind), piece(page, "card-go", "›"));
  const name = figure.querySelector("figcaption")?.textContent?.trim() || kind;
  card.append(tile, piece(page, "card-name", name), piece(page, "card-blurb"), meta);
  figure.replaceWith(card);
}

// With no words of its own a picture reads as the name of its file, which says nothing of it.
const shows = (held: Element, at: string): string => {
  const words = held.textContent ?? "";
  return words === at.split(/[\\/]/).pop() ? "" : words;
};

const pictured = (page: Document, held: Element, at: string, lent: Lent) => {
  const image = page.createElement("img");
  image.setAttribute("src", lent.src);
  image.setAttribute("alt", shows(held, at));
  image.setAttribute("loading", "lazy");
  image.setAttribute("decoding", "async");
  if (lent.wide && lent.tall) {
    image.setAttribute("width", String(lent.wide));
    image.setAttribute("height", String(lent.tall));
  }
  held.replaceWith(image);
};

/** The pictures, the sounds, the films, the files and the widgets of a document as its page shows them. What this computer does not hold stays a card that opens it. */
export async function entriesCarded(page: Document, plugin: string): Promise<void> {
  for (const figure of page.querySelectorAll("figure[data-widget]")) widget(page, figure);
  const files = [...page.querySelectorAll("[data-file][data-to]")]
    .map((held) => ({ held, at: held.getAttribute("data-to") ?? "" }))
    .filter(({ at }) => kept(at));
  if (files.length === 0) return;
  const lent = await pluginMedia(
    plugin,
    files.map(({ at }) => at),
  ).catch((): null[] => []);
  if (lent.some((one) => one?.framed)) lendsPlayer(plugin);
  await Promise.all(
    files.map(({ held, at }, nth) => {
      const here = lent[nth];
      const as = playedAs(ending(at));
      if (here && !as && held.getAttribute("data-file") !== "card")
        return pictured(page, held, at, here);
      if (!held.hasAttribute("data-link")) return undefined;
      return here && as ? played(page, held, as, at, here) : filed(page, held, at);
    }),
  );
}
