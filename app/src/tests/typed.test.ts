import { describe, expect, it } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { Filed } from "../core";
import { rowsOf } from "../plugins/calls/interface/rows";
import { gatheredIn, mainsOf } from "../plugins/calls/interface/typed";
import { spokenAs } from "../plugins/kept/offered";

const shows = (id: string, ...sheets: [kind: string, title?: string][]): OpenPlugin => ({
  id,
  name: id,
  granted: ["ui.sheets", "ui.sheets-others"],
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [],
    sheets: sheets.map(([kind, title]) => ({
      kind,
      entry: "sheet.html",
      ...(title && { row: { title, icon: "book" } }),
    })),
  },
});

const doc = (id: string, more: Partial<Filed> = {}): Filed => ({
  id,
  file: `f-${id}`,
  title: id,
  folder: null,
  archived: false,
  away: false,
  ...more,
});

const plugins = [
  shows("cookbook", ["cookbook/recipe", "Recipes"], ["cookbook/note"]),
  shows("journal", ["diary", "Diary"], ["ideas", "Ideas"]),
];
const held = [
  { kind: "cookbook/recipe", plugin: "cookbook" },
  { kind: "cookbook/note", plugin: "cookbook" },
  { kind: "diary", plugin: "journal" },
  { kind: "ideas", plugin: "journal" },
  { kind: "gone/page", plugin: "gone" },
];
const recipe = { kinds: ["cookbook/recipe"] };

describe("the rows of the types", () => {
  it("are those whose plugin is open and gives one, with Ideas and the diary first", () => {
    expect(rowsOf(plugins, held).map((one) => one.title)).toEqual(["Ideas", "Diary", "Recipes"]);
  });

  it("take the title of the language that is spoken", () => {
    const spoken = spokenAs(
      { ...plugins[0], locales: { es: { sheets: { "cookbook/recipe": "Recetas" } } } },
      ["es", "en"],
    );
    const said = rowsOf([spoken], held);
    expect(said.map((one) => one.title)).toEqual(["Recetas"]);
  });
});

describe("the documents of a type", () => {
  const rows = rowsOf(plugins, held);

  it("open by the oldest of the person's own that is still in the library", () => {
    const docs = [
      doc("4", recipe),
      doc("0", { ...recipe, away: true }),
      doc("1", { ...recipe, guest: "Ana" }),
      doc("2", { ...recipe, pageOf: "9" }),
      doc("3", recipe),
    ];
    expect(mainsOf(docs, rows).get("cookbook/recipe")).toBe("f-3");
  });

  it("stand under their row, and an archived one or a page does not", () => {
    const docs = [
      doc("1", recipe),
      doc("2", recipe),
      doc("3", { ...recipe, away: true }),
      doc("4", { ...recipe, pageOf: "1" }),
      doc("5"),
      doc("6", { kinds: ["cookbook/note"] }),
    ];
    const all = gatheredIn(docs, rows, mainsOf(docs, rows));
    const [, , recipes] = all;
    expect(recipes.main?.id).toBe("1");
    expect(recipes.under.map((one) => one.id)).toEqual(["2"]);
  });

  it("keep the sheet of ideas that is read, and the books of the diary by year with none that opens", () => {
    const docs = [
      doc("1", { title: "Diary 2025", diary: true }),
      doc("2", { title: "Diary 2026", diary: true }),
      doc("3", { kinds: ["ideas"] }),
      doc("4"),
    ];
    const mains = mainsOf(docs, rows, "f-4");
    const [ideas, diary] = gatheredIn(docs, rows, mains);
    expect([ideas.main?.id, ideas.under.map((one) => one.id)]).toEqual(["4", ["3"]]);
    expect([diary.main, diary.under.map((one) => one.id)]).toEqual([undefined, ["2", "1"]]);
  });
});
