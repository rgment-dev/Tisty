import type { BlockDrawArgs } from "tisty-api";
import type { OpenPlugin } from "../../api/pluginOpened";
import { lit } from "../../ui/lit";
import { reads } from "../door/methods";
import { mountPlugin } from "../frame";
import { grantsOf } from "../kept/grants";
import { checks } from "../kept/linkedCheck";
import { DRAWS, DRAWS_TEXT } from "../kept/methodPermissions";
import {
  type BlockSource,
  type Picture,
  type Pictured,
  pages,
  pictured,
  pictureKey,
} from "../kept/picture";

export const BLOCK_DRAW = "block.draw";
export const PICTURE_WITHIN_MS = 8_000;
// A document of many blocks takes longer, but a plugin never keeps the person waiting past its share for each.
export const PICTURES_WITHIN_MS = 20_000;
export const EACH_PICTURE_MS = 1_000;
const HIGH = 900;
const MOST_LETTERS = 2_000;
const MOST_TIMES_TALLER = 100;
const MOST_ABOVE = 200;

const timesTaller = (svg: string): number => {
  const root = new DOMParser().parseFromString(svg, "image/svg+xml").documentElement;
  return Number(root.getAttribute("height")) / Number(root.getAttribute("width"));
};

const measuredIn = (said: unknown, svg: string): Omit<Picture, "svg" | "title"> => {
  const { letters, whole, above } = said as Record<"letters" | "whole" | "above", unknown>;
  const room = typeof above === "number" && above > 0 && above <= MOST_ABOVE ? { above } : {};
  if (typeof letters !== "number" || !(letters > 0 && letters <= MOST_LETTERS)) return room;
  return timesTaller(svg) <= MOST_TIMES_TALLER ? { letters, whole: whole === true, ...room } : room;
};

// The size of the words on paper and on the web, which a page not drawn on the screen has no other way to know.
const WORDS = 15;

// A page drawing one block never asks for words drawn, which may hold that very block and would open it again.
export const readsToDraw = (plugin: string) => {
  const { [DRAWS]: _, [DRAWS_TEXT]: __, ...rest } = reads(plugin);
  return rest;
};

// In the window but unseen: a frame outside it, or one not displayed, is never told to draw.
const roomFor = (width: number, dark: boolean): HTMLElement => {
  const room = document.createElement("div");
  room.inert = true;
  room.setAttribute("aria-hidden", "true");
  if (dark) room.dataset.theme = "dark";
  room.style.cssText = `${dark ? "" : lit()};position:fixed;left:0;top:0;width:${width}px;height:${HIGH}px;font-size:${WORDS}px;opacity:0;pointer-events:none;z-index:-1`;
  document.body.append(room);
  return room;
};

export interface Drawer {
  // Null for a block its page cannot draw; a page that is silent or stopped throws.
  draw(about: BlockDrawArgs, withinMs: number): Promise<Picture | null>;
  stop(): void;
  readonly stopped: boolean;
}

export const drawer = (
  { plugin, page, title }: Pictured,
  width: number,
  dark: boolean,
  look?: HTMLElement,
  zoom = 1,
): Drawer => {
  const room = roomFor(width, dark);
  room.style.zoom = String(zoom);
  try {
    const { frame, bridge } = mountPlugin(
      room,
      { id: plugin.id, page: "block-picture", entry: page, from: plugin },
      {
        methods: { ...readsToDraw(plugin.id), ...checks(plugin) },
        grants: grantsOf(plugin),
        off: plugin.off,
      },
      look ?? room,
    );
    frame.style.cssText = "display:block;width:100%;height:100%;border:0";
    return {
      async draw(about, withinMs) {
        room.style.width = `${about.width}px`;
        try {
          const said = await bridge.call(BLOCK_DRAW, about, withinMs);
          const svg = pictured(said);
          return svg ? { svg, title, ...measuredIn(said, svg) } : null;
        } catch (error) {
          if ((error as { code?: unknown } | null)?.code === "failed") return null;
          throw error;
        }
      },
      stop() {
        bridge.stop();
        room.remove();
      },
      get stopped() {
        return bridge.stopped;
      },
    };
  } catch (error) {
    room.remove();
    throw error;
  }
};

// A plugin that does not answer in time, or stops, leaves the rest of its blocks as their code.
const drawnBy = async (
  by: Pictured,
  asked: readonly BlockSource[],
  width: number,
  dark: boolean,
  found: Map<string, Picture>,
  within: number,
) => {
  const until = Date.now() + within;
  let one: Drawer | undefined;
  try {
    one = drawer(by, width, dark);
    for (const { language, source } of asked) {
      const left = Math.min(PICTURE_WITHIN_MS, until - Date.now());
      if (left <= 0) return;
      const picture = await one.draw({ language, source, width, dark }, left);
      if (picture) found.set(pictureKey({ language, source }), picture);
    }
  } catch {
    return;
  } finally {
    one?.stop();
  }
};

/** The blocks their plugins drew for where no page runs, by `pictureKey`; any other stays as its code. */
export const blockPictures = async (
  asked: readonly BlockSource[],
  width: number,
  plugins: readonly OpenPlugin[],
  dark = false,
  within = Number.POSITIVE_INFINITY,
): Promise<ReadonlyMap<string, Picture>> => {
  const known = pages(plugins);
  const work = new Map<string, { by: Pictured; blocks: Map<string, BlockSource> }>();
  for (const one of asked) {
    const by = known.get(one.language);
    if (!by || !one.source.trim()) continue;
    const at = `${by.plugin.id}/${by.page}`;
    const held = work.get(at) ?? { by, blocks: new Map() };
    held.blocks.set(pictureKey(one), one);
    work.set(at, held);
  }
  const found = new Map<string, Picture>();
  await Promise.all(
    Array.from(work.values(), ({ by, blocks }) => {
      const share = PICTURES_WITHIN_MS + blocks.size * EACH_PICTURE_MS;
      const asked = Array.from(blocks.values());
      return drawnBy(by, asked, Math.round(width), dark, found, Math.min(within, share));
    }),
  );
  return found;
};

export type Looks = { readonly light: string; readonly dark: string } | null;

export const blockLooks = async (
  asked: readonly BlockSource[],
  width: number,
  plugins: readonly OpenPlugin[],
): Promise<(block: BlockSource) => Looks | undefined> => {
  const known = pages(plugins);
  const [light, dark] = await Promise.all([
    blockPictures(asked, width, plugins, false),
    blockPictures(asked, width, plugins, true),
  ]);
  return (block) => {
    if (!known.has(block.language) || !block.source.trim()) return undefined;
    const [day, night] = [light, dark].map((one) => one.get(pictureKey(block))?.svg);
    return day && night ? { light: day, dark: night } : null;
  };
};
