import words from "./pictures/words.json";

const FILES = import.meta.glob<string>("./pictures/*.svg", {
  eager: true,
  query: "?raw",
  import: "default",
});

const SAID: Record<string, string> = words;

/** One picture of the guide, in one look, and what it shows in words. */
export const drawnAs = (name: string, dark: boolean) => ({
  svg: FILES[`./pictures/${name}.${dark ? "dark" : "light"}.svg`],
  said: SAID[name],
});
