import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { answers, card, DOC, FOLDER, press, sentBy } from "../recipes.ts";

const DENIED = "What Tisty says of denied";

test("only the recipes are listed, and one pressed is opened", async (t) => {
  for (const without of [[], ["ui.open", "history.restore"]]) {
    const mine = await tisty(t, { without, answers });
    const view = await mine.open("view.html");
    const items = [
      card(),
      card({ id: "b", kind: "doc", title: "Trip" }),
      card({ id: "c", title: null }),
    ];
    await mine.change(view, "docs.list", { items, apart: [], next: null });
    assert.deepEqual(await view.getByRole("listitem").allInnerTexts(), ["Soup", "Untitled"]);
    await press(view, "Soup");
    await eventually(() => mine.asked("ui.open").length === 1, "it is asked for");
    assert.deepEqual(mine.asked("ui.open")[0]?.args, { kind: "doc", id: DOC });
    assert.equal(await view.getByRole("alert").count(), 0);
  }
});

test("a new recipe goes in the folder of the recipes, and opens", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await mine.open("view.html");
  await mine.change(view, "docs.list", { items: [], apart: [], next: null });
  await view.getByText("You have no recipes yet.").waitFor();
  await press(view, "New recipe");
  await eventually(() => mine.asked("ui.open").length === 1, "it opens");
  assert.deepEqual(mine.asked("docs.createFolder")[0]?.args, { name: "Recipes", icon: "book" });
  assert.equal(sentBy(mine, "docs.create").folder, FOLDER);
});

test("without docs.organize a new recipe goes in no folder", async (t) => {
  const mine = await tisty(t, { without: ["docs.organize"], answers });
  const view = await mine.open("view.html");
  await press(view, "New recipe");
  await eventually(() => mine.asked("ui.open").length === 1, "it opens");
  assert.equal(mine.asked("docs.createFolder")[0]?.refused, "denied");
  assert.equal(Object.hasOwn(mine.asked("docs.create")[0]?.args as object, "folder"), false);
});

test("without docs.write no recipe is made, and it says why", async (t) => {
  const mine = await tisty(t, { without: ["docs.write"], answers });
  const view = await mine.open("view.html");
  await press(view, "New recipe");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  assert.equal(mine.asked("docs.create")[0]?.refused, "denied");
});

test("a file of any format becomes a recipe, whole and with its name", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await mine.open("view.html");
  await press(view, "Bring one from a file");
  await eventually(() => mine.asked("docs.create").length === 1, "it is made");
  const { text = "" } = sentBy(mine, "docs.create");
  assert.ok(text.endsWith("# stew\n\nStew\n\n- Peas\n"), text);
});

test("a person who chooses no file makes nothing", async (t) => {
  const none = { answer: "declined", items: [] } as const;
  const mine = await tisty(t, { answers: { ...answers, "places.ask": none } });
  const view = await mine.open("view.html");
  await press(view, "Bring one from a file");
  await eventually(() => mine.asked("places.ask").length === 1, "it is asked for");
  assert.equal(await view.getByRole("alert").count(), 0);
  assert.equal(mine.asked("docs.create").length, 0);
});

test("without files.pick, or when the file is refused, it says why", async (t) => {
  const shut = await tisty(t, { without: ["files.pick"], answers });
  const view = await shut.open("view.html");
  await press(view, "Bring one from a file");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  assert.equal(shut.asked("places.ask")[0]?.refused, "denied");
  const mine = await tisty(t, { answers: { ...answers, "files.read": refuses("denied") } });
  const other = await mine.open("view.html");
  await press(other, "Bring one from a file");
  await other.getByRole("alert").getByText(DENIED).waitFor();
  assert.equal(mine.asked("docs.create").length, 0);
});

test("docs.list denied: it says why instead of an empty page", async (t) => {
  const mine = await tisty(t, { without: ["docs.read"], answers });
  const view = await mine.open("view.html");
  await view.getByRole("alert").getByText(DENIED).waitFor();
});
