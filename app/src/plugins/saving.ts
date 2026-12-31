import type { Answered, SaveKind as KindNow } from "tisty-api";
import type { OpenPlugin } from "../api/pluginOpened";
import { pluginSave, pluginSaveMade } from "../api/plugins";
import { t } from "../locales";
import { argued } from "./kept/argued";
import { type Hand, handless } from "./kept/gesture";
import { inert } from "./kept/inert";
import type { Methods } from "./kept/method";
import { LONGEST_TEXT, painted, saidBy } from "./kept/painting";
import { pictured } from "./kept/picture";
import { BridgeRefusal } from "./kept/refusal";
import type { SaveKind, UiSaveArgs } from "./kept/types";

export const SAVE_METHOD = "ui.save";
const LONGEST_NAME = 200;
const LONGEST_KEPT = 120;
const PICTURES = { png: "image/png", jpg: "image/jpeg", svg: null } as const;
const WORDS = ["csv", "txt", "md"] as const;
const WORDS_NEXT = ["json", "ics", "opml", "html"] as const;
const ONLY_BYTES = ["gif", "webp", "zip"] as const;
// What Tisty writes from a table, and nobody else.
const TABLED = ["xlsx"] as const;
const KINDS: readonly SaveKind[] = ["png", "jpg", "svg", ...WORDS];
const KINDS_NEXT: readonly SaveKind[] = [...KINDS, ...WORDS_NEXT, ...ONLY_BYTES, ...TABLED];
const ASKED = ["kind", "name", "text"] as const;
const ASKED_NEXT = [...ASKED, "bytes", "table"] as const;

const HALVED = /\p{Surrogate}/gu;

const isPicture = (kind: SaveKind): kind is keyof typeof PICTURES => kind in PICTURES;

type Asked = Pick<UiSaveArgs, "kind" | "name"> &
  ({ readonly text: string } | { readonly bytes: string } | { readonly table: string });

const oneOf = <K extends SaveKind>(kinds: readonly K[], kind: unknown): kind is K =>
  kinds.some((one) => one === kind);

// A number that is none would go as nothing, and the person would find an empty cell.
const tabled = (table: unknown): string | undefined => {
  try {
    return JSON.stringify(table, (_, one: unknown) => {
      if (typeof one === "number" && !Number.isFinite(one)) throw new BridgeRefusal("invalid");
      return one;
    });
  } catch {
    return undefined;
  }
};

const askedOf = (args: unknown, next = false): Asked => {
  const { kind, name, text, bytes, table } = argued(args, next ? ASKED_NEXT : ASKED);
  const given = [text, bytes, table].filter((one) => one !== undefined).length;
  const content = text ?? bytes ?? tabled(table);
  const nameless = name === undefined;
  if (!oneOf(next ? KINDS_NEXT : KINDS, kind) || given !== 1 || typeof content !== "string")
    throw new BridgeRefusal("invalid");
  if (oneOf(TABLED, kind) !== (table !== undefined)) throw new BridgeRefusal("invalid");
  if (text !== undefined && oneOf(ONLY_BYTES, kind)) throw new BridgeRefusal("invalid");
  if (!nameless && (typeof name !== "string" || name.length > LONGEST_NAME))
    throw new BridgeRefusal("invalid");
  if (content.length > LONGEST_TEXT) throw new BridgeRefusal("too-big");
  const named = nameless ? {} : { name };
  if (text !== undefined) return { kind, text: content, ...named };
  return bytes !== undefined
    ? { kind, bytes: content, ...named }
    : { kind, table: content, ...named };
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
  if ("table" in asked) {
    const { table } = asked;
    return (plugin, name) => pluginSaveMade(plugin, name, kind, { table });
  }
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
  if (code === "invalid" && name !== undefined)
    return new BridgeRefusal("invalid", { data: { field: name } });
  if (code === undefined || !JUDGED.includes(code)) return saidBy(error);
  return new BridgeRefusal("unfit", { reason: { code, ...(name === undefined ? {} : { name }) } });
};

export const namedAfter = (title: string, nth: number): string => {
  const base = title.replace(/[\\/:*?"<>|\p{Cc}]/gu, "").trim() || t("untitledDoc");
  const which = nth > 0 ? `-${nth + 1}` : "";
  return `${base.slice(0, LONGEST_KEPT - which.length)}${which}`;
};

export const saves = (
  { id, speaksNext }: Pick<OpenPlugin, "id" | "speaksNext">,
  allowed: () => boolean,
  hand: Hand,
  named: () => string | Promise<string>,
): Methods => ({
  [SAVE_METHOD]: {
    permission: SAVE_METHOD,
    patient: true,
    run: async (args) => {
      const asked = askedOf(args, speaksNext);
      if (!allowed() || !(await hand.claim())?.()) throw handless();
      const [save, given] = await Promise.all([saveOf(asked), asked.name ?? named()]);
      return save(id, given.replace(HALVED, "")).catch((error: unknown) => {
        throw whyNot(error);
      });
    },
  },
});
