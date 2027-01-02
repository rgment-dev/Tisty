import type { PluginCapture, PluginCaptureWords } from "tisty-api";
import type { OpenPlugin } from "../../api/pluginOpened";
import { pluginCaptureWritten } from "../../api/plugins";
import { chainOf } from "../../locales";
import { stored } from "../../stored";
import { offered } from "./offered";
import { BridgeRefusal } from "./refusal";

export const CAPTURE_METHOD = "capture.keep";

// What Rust says the open plugins add to the quick capture, with their words by language.
export interface CaptureModes {
  readonly plugin: string;
  readonly name: string;
  readonly official: boolean;
  /** One that is opening or shut keeps its modes, and what is written waits for it. */
  readonly open: boolean;
  readonly captures: readonly PluginCapture[];
  readonly locales: Readonly<
    Record<
      string,
      { readonly name?: string; readonly captures: Readonly<Record<string, PluginCaptureWords>> }
    >
  >;
}

export interface CaptureHanded {
  readonly ticket: string;
  readonly plugin: string;
  readonly mode: string;
  readonly text: string;
}

export type CaptureEnded =
  | { readonly how: "kept" }
  | { readonly how: "refused"; readonly said: string }
  | { readonly how: "off" }
  // No answer came: the words may be written or not.
  | { readonly how: "slow" }
  | { readonly how: "failed" };

export type ModeKey = `plugin:${string}/${string}`;

export interface CaptureMode extends PluginCapture {
  readonly key: ModeKey;
  readonly plugin: string;
  readonly name: string;
  readonly official: boolean;
}

/** Whether an open plugin has a mode that may have a shortcut of its own. */
export const anyShortcut = (plugins: readonly OpenPlugin[]): boolean =>
  plugins.some((plugin) => offered(plugin).captures?.some((one) => one.shortcut));

/** As the settings keep what was picked for it. */
export const pickedAs = ({ plugin, id }: CaptureMode): string => `${plugin}/${id}`;

export const isPluginMode = (mode: string): mode is ModeKey => mode.startsWith("plugin:");

// In the spoken language, then in English, then the manifest's own words, as the rest of what a plugin shows.
export const modesOf = (
  open: readonly CaptureModes[],
  chain: readonly string[] = chainOf(),
): CaptureMode[] =>
  open.flatMap(({ plugin, name, official, captures, locales }) => {
    const said = chain.flatMap((tag) => locales[tag] ?? []);
    const called = said.find((one) => one.name !== undefined)?.name ?? name;
    return captures.map((one): CaptureMode => {
      const word = (key: keyof PluginCaptureWords): string =>
        said.map((words) => words.captures[one.id]?.[key]).find((w) => w !== undefined) ?? one[key];
      return {
        ...one,
        title: word("title"),
        hint: word("hint"),
        to: word("to"),
        key: `plugin:${plugin}/${one.id}`,
        plugin,
        name: called,
        official,
      };
    });
  });

// What was kept in a mode whose plugin has not said it wrote it, with the mode as it was: it outlives the capture
// being put away, Tisty closing, and the plugin itself.
export interface Unkept {
  readonly text: string;
  readonly mode: CaptureMode;
  /** Handed to its plugin with no word since, so it may be written already. */
  readonly sent?: boolean;
  /** When it was handed over. */
  readonly at?: number;
}

const sound = (key: string, one: unknown): one is Unkept => {
  const { text, mode } = (one ?? {}) as Partial<Unkept>;
  const words = [mode?.id, mode?.plugin, mode?.name, mode?.title, mode?.hint, mode?.to, mode?.icon];
  return (
    typeof text === "string" &&
    mode?.key === key &&
    words.every((word) => typeof word === "string") &&
    typeof mode.official === "boolean"
  );
};

export const unkept = stored<Readonly<Record<string, Unkept>>>("tisty.captures", (said) =>
  Object.fromEntries(
    Object.entries(said).filter((one): one is [string, Unkept] => sound(one[0], one[1])),
  ),
);

export const holdWords = (mode: CaptureMode, text: string, at?: number): void => {
  unkept.put({ ...unkept.current(), [mode.key]: { text, mode, sent: at !== undefined, at } });
};

export const letWordsGo = (key: ModeKey): void => {
  const { [key]: _gone, ...rest } = unkept.current();
  unkept.put(rest);
};

// A plugin may write the words and Tisty close before hearing so: found where it writes, they are not offered again.
export const letWrittenGo = (): Promise<unknown> =>
  Promise.allSettled(
    Object.values(unkept.current()).map(async ({ text, mode, sent, at }) => {
      if (!sent || at === undefined) return;
      const written = await pluginCaptureWritten(mode.plugin, text, at);
      if (written && unkept.current()[mode.key]?.text === text) letWordsGo(mode.key);
    }),
  );

// Then any that still holds words though its plugin is gone.
export const withUnkept = (
  added: readonly CaptureMode[],
  held: Readonly<Record<string, Unkept>>,
): CaptureMode[] => [
  ...added,
  ...Object.values(held)
    .map((one) => one.mode)
    .filter((mode) => !added.some((one) => one.key === mode.key)),
];

const isRecord = (said: unknown): said is Readonly<Record<string, unknown>> =>
  typeof said === "object" && said !== null;

// Null alone says the words are kept: any other answer leaves them in the capture, since they may come twice but never be lost.
export const endedAs = (answer: unknown): CaptureEnded =>
  answer === null ? { how: "kept" } : { how: "failed" };

export const notKept = (error: unknown): CaptureEnded => {
  const theirs = error instanceof BridgeRefusal ? error.theirs : undefined;
  if (theirs?.message !== "unfit" || !isRecord(theirs.data)) return { how: "failed" };
  const { reason } = theirs.data;
  return typeof reason === "string" ? { how: "refused", said: reason } : { how: "failed" };
};
