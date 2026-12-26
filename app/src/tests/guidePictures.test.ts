import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { diagramsOpened, guideFences, oldPictures, PICTURES } from "../../scripts/guideFences";
import { PICTURED } from "../guide/pictured";

const read = (name: string) => readFileSync(join(PICTURES, name), "utf8");
const fences = guideFences();
const names = fences.map(({ name }) => name).sort();

describe("the pictures of the guide", () => {
  it("were drawn from the words the guide says now: `node app/scripts/guide-pictures.mjs` draws them again", () => {
    expect(oldPictures()).toEqual([]);
  });

  it("are told apart when the guide says something else, or no longer has the diagram", () => {
    const [first, second, ...rest] = fences;
    expect(oldPictures([{ ...first, source: `${first.source}  X --> Y` }, ...rest])).toEqual([
      first.name,
      second.name,
    ]);
  });

  it("leave no diagram of the guide or the help out", () => {
    expect(diagramsOpened()).toBe(fences.length);
  });

  it("come in light and in dark, with none left over", () => {
    const drawn = readdirSync(PICTURES).filter((one) => one.endsWith(".svg"));
    expect(drawn.sort()).toEqual(
      names.flatMap((name) => [`${name}.dark.svg`, `${name}.light.svg`]).sort(),
    );
  });

  it("say in words what each one shows", () => {
    const words: Record<string, string> = JSON.parse(read("words.json"));
    expect(Object.keys(words).sort()).toEqual(names);
    for (const said of Object.values(words)) expect(said.trim()).not.toBe("");
  });

  it("run nothing and reach nothing outside themselves", () => {
    for (const name of names.flatMap((one) => [`${one}.light.svg`, `${one}.dark.svg`])) {
      const svg = new DOMParser().parseFromString(read(name), "image/svg+xml");
      expect(svg.querySelector("parsererror"), name).toBeNull();
      for (const one of svg.querySelectorAll("*")) {
        expect(one.localName, name).not.toMatch(/^(script|style|a|image|use|foreignObject)$/);
        for (const { name: said, value } of one.attributes) {
          expect(said, name).not.toMatch(/^on|href/);
          if (value.includes("url(")) expect(value, name).toMatch(/^url\(#[\w-]+\)$/);
        }
      }
    }
  });

  it("are shown for the words they were drawn from, in each look, and say what they show", async () => {
    const { source } = fences.find(({ name }) => name === "es-reference-2") ?? { source: "" };
    const looks = await Promise.all([PICTURED.draw(source, false), PICTURED.draw(source, true)]);
    for (const svg of looks) {
      const drawn = new DOMParser().parseFromString(svg ?? "", "image/svg+xml").documentElement;
      expect(drawn.getAttribute("role")).toBe("img");
      expect(drawn.getAttribute("aria-label")).toContain("Ana le pregunta a Luis");
      expect(drawn.textContent).toContain("Sí, ayer");
    }
    expect(looks[0]).not.toBe(looks[1]);
    expect(PICTURED.has(source.replace(/\n/g, "\r\n"))).toBe(true);
  });

  it("can all be read as an image, whatever their words hold", async () => {
    const words: Record<string, string> = JSON.parse(read("words.json"));
    for (const { name, source } of fences) {
      const svg = await PICTURED.draw(source, false);
      const drawn = new DOMParser().parseFromString(svg ?? "", "image/svg+xml");
      expect(drawn.querySelector("parsererror"), name).toBeNull();
      expect(drawn.documentElement.getAttribute("aria-label")).toBe(words[name]);
    }
  });

  it("are not shown for words that changed", async () => {
    const { source } = fences[0];
    expect(PICTURED.has(`${source}  X --> Y`)).toBe(false);
    expect(await PICTURED.draw(`${source}  X --> Y`, false)).toBeNull();
  });
});
