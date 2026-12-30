import type { Answered, SaveKind as KindNow } from "tisty-api";
import { pluginSave, pluginSaveMade } from "../api/plugins";
import { PLUGIN_API_NEXT } from "../featureFlags";
import { t } from "../locales";
import { argued } from "./argued";
import { BridgeRefusal, type Methods } from "./bridge";
import { type Hand, handless } from "./gesture";
import { inert } from "./inert";
import type { SaveKind, UiSaveArgs } from "./next/types";
import { LONGEST_TEXT, painted, saidBy } from "./painting";
import { pictured } from "./pictures";

export const SAVE_METHOD = "ui.save";
const LONGEST_NAME = 200;
const LONGEST_KEPT = 120;
const PICTURES = { png: "image/png", jpg: "image/jpeg", svg: null } as const;
const WORDS = ["csv", "txt", "md"] as const;
const WORDS_NEXT = ["json", "ics", "opml", "html"] as const;
const ONLY_BYTES = ["gif", "webp", "zip", "epub", "xlsx"] as const;
const KINDS: readonly SaveKind[] = [
  "png",
  "jpg",
  "svg",
  ...WORDS,
  ...(PLUGIN_API_NEXT ? [...WORDS_NEXT, ...ONLY_BYTES] : []),
];
const ASKED = ["kind", "name", "text", ...(PLUGIN_API_NEXT ? (["bytes"] as const) : [])] as const;

const HALVED = /\p{Surrogate}/gu;

const isPicture = (kind: SaveKind): kind is keyof typeof PICTURES => kind in PICTURES;

type Asked = Pick<UiSaveArgs, "kind" | "name"> &
  ({ readonly text: string } | { readonly bytes: string });

const oneOf = <K extends SaveKind>(kinds: readonly K[], kind: unknown): kind is K =>
  kinds.some((one) => one === kind);

const askedOf = (args: unknown): Asked => {
  const { kind, name, text, bytes } = argued(args, ASKED);
  const said = text === undefined ? { bytes } : { text };
  const [content] = Object.values(said);
  const both = text !== undefined && bytes !== undefined;
  const nameless = name === undefined;
  if (!oneOf(KINDS, kind) || both || typeof content !== "string")
    throw new BridgeRefusal("invalid");
  if (text !== undefined && oneOf(ONLY_BYTES, kind)) throw new BridgeRefusal("invalid");
  if (!nameless && (typeof name !== "string" || name.length > LONGEST_NAME))
    throw new BridgeRefusal("invalid");
  if (content.length > LONGEST_TEXT) throw new BridgeRefusal("too-big");
  return { kind, ...(said as { text: string } | { bytes: string }), ...(nameless ? {} : { name }) };
};

// Words beside it in a `switch` are what a drawing keeps for who cannot show its HTML.
const spelledBeside = (held: Element): boolean =>
  held.parentElement?.localName === "switch" &&
  Array.from(held.parentElement.children).some(
    (one) => one.localName === "text" && one.textContent?.trim(),
  );

const losesWords = (svg: string): boolean =>
  Array.from(
    new DOMParser()
      .parseFromString(svg, "image/svg+xml")
      .getElementsByTagNameNS("http://www.w3.org/2000/svg", "foreignObject"),
  ).some((one) => one.textContent?.trim() && !spelledBeside(one));

const made = async (kind: KindNow, text: string): Promise<Uint8Array> => {
  if (!isPicture(kind)) return new TextEncoder().encode(text);
  const svg = pictured({ svg: text }, Number.POSITIVE_INFINITY);
  if (!svg) throw new BridgeRefusal("invalid");
  const type = PICTURES[kind];
  // An SVG leaves Tisty without any HTML it holds, and the words written in it would go unsaid.
  if (!type && losesWords(svg))
    throw new BridgeRefusal("unfit", { reason: { code: "svgLosesWords" } });
  return type ? painted(svg, type) : new TextEncoder().encode(inert(svg));
};

const spelled = (bytes: string): string => {
  try {
    const each = Uint8Array.from(atob(bytes), (one) => one.charCodeAt(0));
    return new TextDecoder("utf-8", { fatal: true }).decode(each);
  } catch {
    throw new BridgeRefusal("invalid");
  }
};

type Save = (plugin: string, name: string) => Promise<Answered>;

// What Tisty paints or cleans goes as it leaves it, and what the plugin made goes to be judged.
const saveOf = async (asked: Asked): Promise<Save> => {
  const { kind } = asked;
  const text = "text" in asked ? asked.text : kind === "svg" ? spelled(asked.bytes) : undefined;
  if (text !== undefined && (isPicture(kind) || oneOf(WORDS, kind))) {
    const bytes = Array.from(await made(kind, text));
    return (plugin, name) => pluginSave(plugin, name, kind, bytes);
  }
  const content = "text" in asked ? { text: asked.text } : { bytes: asked.bytes };
  return (plugin, name) => pluginSaveMade(plugin, name, kind, content);
};

const JUDGED: readonly unknown[] = ["saveOtherKind", "saveRuns", "saveHolds", "saveBrings"];

const whyNot = (error: unknown): BridgeRefusal => {
  const { code, name } = (error ?? {}) as { readonly code?: string; readonly name?: string };
  if (code === undefined || !JUDGED.includes(code)) return saidBy(error);
  return new BridgeRefusal("unfit", { reason: { code, ...(name === undefined ? {} : { name }) } });
};

export const namedAfter = (title: string, nth: number): string => {
  const base = title.replace(/[\\/:*?"<>|\p{Cc}]/gu, "").trim() || t("untitledDoc");
  const which = nth > 0 ? `-${nth + 1}` : "";
  return `${base.slice(0, LONGEST_KEPT - which.length)}${which}`;
};

export const saves = (
  plugin: string,
  allowed: () => boolean,
  hand: Hand,
  named: () => string | Promise<string>,
): Methods => ({
  [SAVE_METHOD]: {
    permission: SAVE_METHOD,
    patient: true,
    run: async (args) => {
      const asked = askedOf(args);
      if (!allowed() || !(await hand.claim())?.()) throw handless();
      const [save, given] = await Promise.all([saveOf(asked), asked.name ?? named()]);
      return save(plugin, given.replace(HALVED, "")).catch((error: unknown) => {
        throw whyNot(error);
      });
    },
  },
});
