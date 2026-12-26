import mermaid from "mermaid";
import { printOf } from "../src/guide/picturePrint";
import { flattened } from "../../packages/tisty-editor/src/flattening";
import { mermaidSettings, themesAsBefore } from "../../packages/tisty-sheet/src/diagrams";
import type { Fence } from "./guideFences";

const INTER = '"Inter Variable"';
// Boxes are measured in the widest of the faces a reader may have, so no label outgrows its own.
const SHOWN_IN = "Inter Variable, Inter, Segoe UI, system-ui, sans-serif";

type Drawn = { readonly name: string; readonly light: string; readonly dark: string };

// In the dark theme Mermaid writes the root of a mind map and the first branch grey on grey.
const ROOT_WORDS = "#141416";

const drawnIn = async (source: string, dark: boolean, name: string): Promise<string> => {
  const settings = mermaidSettings(dark, source, INTER);
  mermaid.initialize({
    ...settings,
    htmlLabels: false,
    flowchart: { htmlLabels: false },
    deterministicIds: true,
    themeVariables: { ...settings.themeVariables, ...(dark && { gitBranchLabel0: ROOT_WORDS }) },
  });
  const { svg } = await mermaid.render(name, themesAsBefore(source));
  const room = document.createElement("div");
  room.innerHTML = svg;
  document.body.append(room);
  const live = room.querySelector("svg");
  // A Gantt chart marks the day it was drawn, which in a picture kept for months would pass for today.
  for (const today of room.querySelectorAll("g.today")) today.remove();
  const flat = live && flattened(live, name);
  room.remove();
  if (!flat) throw new Error(`draws nothing:\n${source}`);
  const kind = live.getAttribute("aria-roledescription");
  return flat.replace(/^<svg\b/, `<svg data-print="${printOf(source)}" aria-roledescription="${kind}"`).replaceAll(/font-family="[^"]*"/g, `font-family="${SHOWN_IN}"`);
};

/** Draws each diagram of the guide and the help, one at a time. Only `scripts/guide-pictures.mjs` loads this. */
export const drawAll = async (): Promise<void> => {
  const fences: Fence[] = await (await fetch("/sources")).json();
  // A label is measured in the font it is shown in, and a face not yet loaded would measure as another.
  await document.fonts.load(`16px ${INTER}`, fences.map(({ source }) => source).join(""));
  const drawn: Drawn[] = [];
  for (const { name, source } of fences) {
    // The page tells two copies of a drawing apart by a name of this shape.
    const named = `tisty-diagram-${Number.parseInt(printOf(source), 16)}`;
    drawn.push({
      name,
      light: await drawnIn(source, false, `${named}-l`),
      dark: await drawnIn(source, true, `${named}-d`),
    });
  }
  await fetch("/drawn", { method: "POST", body: JSON.stringify(drawn) });
};
