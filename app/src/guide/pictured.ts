import { escaped, type Pictures, readable } from "tisty-editor/read";
import { printOf } from "./picturePrint";
import prints from "./pictures/prints.json";

const NAMES = new Map(Object.entries(prints).map(([name, print]) => [print, name]));
const LETTERS = 16;

const nameOf = (source: string) => NAMES.get(printOf(source));

/** The diagrams of the guide and the help, drawn before Tisty was built: words that changed since have none. */
export const PICTURED: Pictures = {
  has: (source) => nameOf(source) !== undefined,
  draw: async (source, dark) => {
    const name = nameOf(source);
    if (name === undefined) return null;
    // The pictures weigh more than the page that shows them, so they come only for one that has them.
    const drawn = await import("./drawn").catch(() => null);
    if (!drawn) return null;
    const { svg, said } = drawn.drawnAs(name, dark);
    return readable(svg.trim(), LETTERS).replace(
      /^<svg\b/,
      `<svg aria-label="${escaped(said).replace(/"/g, "&quot;")}"`,
    );
  },
};
