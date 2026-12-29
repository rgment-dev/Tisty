import type { TalkState, TalkStep } from "tisty-api";
import { en } from "./en.ts";
import { es } from "./es.ts";
import { fr } from "./fr.ts";

export interface Words {
  readonly start: string;
  readonly about: Readonly<Record<"doc" | "task", string>>;
  readonly none: string;
  readonly loading: string;
  readonly failed: string;
  readonly back: string;
  readonly stop: string;
  readonly close: string;
  readonly handOff: string;
  readonly save: string;
  readonly saved: string;
  readonly you: string;
  readonly quote: string;
  readonly thought: string;
  readonly state: Readonly<Record<TalkState, string>>;
  readonly step: Readonly<Record<TalkStep, string>>;
}

/** The words in the language Tisty speaks, or in English when there are none in it. */
export function wordsIn(language: string): Words {
  if (language.startsWith("es")) return es;
  if (language.startsWith("fr")) return fr;
  return en;
}
