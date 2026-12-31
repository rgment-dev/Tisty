import type {
  PluginBarItem,
  PluginBlock,
  PluginCapture,
  PluginCard,
  PluginCommand,
  PluginCreate as PluginCreateBlock,
  PluginLocale,
  PluginSetting,
  PluginSheet,
  PluginTheme,
  PluginTree,
  PluginView,
} from "tisty-api";

/** Without a language, each of its starts is the text of a whole document. */
export type PluginCreate = Omit<PluginCreateBlock, "language"> &
  Partial<Pick<PluginCreateBlock, "language">>;

export interface Contributes {
  readonly commands: readonly PluginCommand[];
  readonly views: readonly PluginView[];
  readonly bars: readonly PluginBarItem[];
  readonly blocks: readonly PluginBlock[];
  readonly settings?: readonly PluginSetting[];
  readonly captures?: readonly PluginCapture[];
  readonly sheets?: readonly PluginSheet[];
  readonly create?: readonly PluginCreate[];
  readonly trees?: readonly PluginTree[];
  readonly cards?: readonly PluginCard[];
}

/** A permission the person left off. One nobody asked them about yet is no answer of theirs. */
export interface LeftOff {
  readonly id: string;
  readonly unasked?: boolean;
}

export interface OpenPlugin {
  readonly id: string;
  // The mark of the installed package: with another one, its frames start again.
  readonly print?: string;
  readonly name: string;
  // Who answers for it: nobody, Tisty's directory, or Tisty after reviewing it.
  readonly provenance?: "loose" | "listed" | "reviewed" | "reviewedToChangeTisty";
  readonly contributes: Contributes;
  readonly granted: readonly string[];
  // What it asks for that the person left off and can turn on in Settings.
  readonly off?: readonly LeftOff[];
  // By language; the window falls back to "en", then to `name` and the manifest's titles.
  readonly locales?: Readonly<Record<string, PluginLocale>>;
  // It may draw the `mermaid` and `mmd` fences. Only the one the person has draw them carries those blocks.
  readonly drawsMermaid?: boolean;
  /** It draws in what the person closed too: it cannot let the words out. */
  readonly lentEverywhere?: boolean;
  // The kinds of event the person let it hear; its frames are told of each, with no answer expected.
  readonly hears?: readonly string[];
  // Its page out of sight closes when nobody has used it for a while, and opens again when it is needed. One that does
  // not has it open all along, whatever it adds.
  readonly sleeps?: boolean;
  // It asks for 1.1. One made for 1.0 is refused what came later, as it was then.
  readonly speaksNext?: boolean;
  // Its colours, checked by Tisty: by mode, each token to its #hex. A mode it leaves out stays Tisty's.
  readonly theme?: PluginTheme;
}
