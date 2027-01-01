import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { answers, card, listed, press } from "../texts.ts";

const ASKED = { kind: "folder", uses: ["in"] };
const DENIED = "What Tisty says of denied";

test("the folder chosen is brought one way, with nowhere to write named", async (t) => {
  const mine = await tisty(t, { answers });
  await press(await mine.open("view.html"), "Choose the folder");
  await eventually(() => mine.asked("mirror.set").length === 1, "it is asked for");
  assert.deepEqual(mine.asked("places.ask")[0]?.args, ASKED);
  assert.deepEqual(mine.asked("mirror.set")[0]?.args, {
    mirrors: [{ mirror: "texts", from: { things: [{ place: "notes" }] }, way: "in" }],
  });
});

test("with no folder chosen nothing is brought", async (t) => {
  const declined = { answer: "declined", items: [] } as const;
  const mine = await tisty(t, { answers: { ...answers, "places.ask": declined } });
  const view = await mine.open("view.html");
  await press(view, "Choose the folder");
  await eventually(() => mine.asked("places.ask").length === 1, "the folder is asked for");
  await view.getByText("Choose a folder, and each text in it").waitFor();
  assert.equal(mine.asked("mirror.set").length, 0);
});

test("on another computer it only asks where the folder is", async (t) => {
  const away = card("a.md", { may: ["place", "drop"], state: "unplaced" });
  const mine = await tisty(t, { answers: { ...answers, "mirror.list": listed(away) } });
  await press(await mine.open("view.html"), "Say where it is on this computer");
  await eventually(() => mine.asked("places.ask").length === 1, "it is asked for");
  assert.deepEqual(mine.asked("places.ask")[0]?.args, { ...ASKED, place: "notes" });
  assert.equal(mine.asked("mirror.set").length, 0);
});

test("one set on another computer is asked for here with the same", async (t) => {
  const waits = {
    ...card("a.md", { may: ["set", "drop"], said: "It waits for your yes" }),
    of: null,
  };
  const mine = await tisty(t, { answers: { ...answers, "mirror.list": listed(waits) } });
  const view = await mine.open("view.html");
  await view.getByText("It waits for your yes").waitFor();
  await press(view, "Bring them here too");
  await eventually(() => mine.asked("mirror.set").length === 1, "it is asked for");
  assert.equal(mine.asked("places.ask").length, 0);
  assert.deepEqual(mine.asked("mirror.set")[0]?.args, {
    mirrors: [{ mirror: "texts", from: { things: [{ place: "notes" }] }, way: "in" }],
  });
});

test("without mirror.in, the view says why it reads nothing", async (t) => {
  const mine = await tisty(t, { without: ["mirror.in"], answers });
  await (await mine.open("view.html")).getByRole("alert").getByText(DENIED).waitFor();
});

for (const [method, name, items] of [
  ["places.ask", "Choose the folder", []],
  ["mirror.set", "Choose the folder", []],
  ["mirror.drop", "Stop", [card("a.md")]],
] as const)
  test(`${method} denied: the view says why`, async (t) => {
    const said = { ...answers, "mirror.list": listed(...items), [method]: refuses("denied") };
    const mine = await tisty(t, { answers: said });
    const view = await mine.open("view.html");
    await press(view, name);
    await view.getByRole("alert").getByText(DENIED).waitFor();
  });

test("mirror.drop answered: it stops, and no file is asked to go", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "mirror.list": listed(card("a.md")) } });
  await press(await mine.open("view.html"), "Stop");
  await eventually(() => mine.asked("mirror.drop").length === 1, "it stops");
  assert.deepEqual(mine.asked("mirror.drop")[0]?.args, { mirror: "texts" });
});
