import type { OpenPlugin } from "../../../api/pluginOpened";
import { blocksOf, isDiagram, offered } from "../../kept/offered";
import { openPlugins, useHosted } from "../../kept/opened";

/** Whether one of these draws the documents of this type; with none, they are documents like any other. */
export const carries = (plugins: readonly OpenPlugin[], kind: string): boolean =>
  plugins.some((one) => offered(one).sheets?.some((sheet) => sheet.kind === kind));

export const carriedNow = (kind: string): boolean => carries(openPlugins(), kind);

/** `opening` until it is known which plugins are open, so what a type gathers is not seen first out of its place. */
export type Carried = "open" | "opening" | "none";

export const useCarried = (kind: string): Carried => {
  const { plugins, loaded } = useHosted();
  if (carries(plugins, kind)) return "open";
  return loaded ? "none" : "opening";
};

/** Whether one of these draws the diagrams that a document holds. */
export const drawsDiagrams = (plugins: readonly OpenPlugin[] = openPlugins()): boolean =>
  blocksOf(plugins).some(isDiagram);
