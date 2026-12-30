import type { TalkState } from "tisty-api";
import { en } from "./en.ts";
import { es } from "./es.ts";
import { fr } from "./fr.ts";

export interface Words {
  readonly question: string;
  readonly ask: string;
  readonly close: string;
  readonly keep: string;
  readonly kept: string;
  readonly failed: string;
  readonly state: Readonly<Record<TalkState, string>>;
}

/** The words in the language Tisty speaks, or in English when there are none in it. */
export function wordsIn(language: string): Words {
  if (language.startsWith("es")) return es;
  if (language.startsWith("fr")) return fr;
  return en;
}
