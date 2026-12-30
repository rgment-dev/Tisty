import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { KIND } from "../../src/core/days.ts";
import { answers, DOC, draft, listed, noting, press, settled, TODAY, told } from "../notes.ts";

const DENIED = "What Tisty says of denied";
const NOTE = "What is it about?";

test("each day shows as Tisty draws it, the last first, with how the week goes", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await noting(mine, ["2026-01-05", TODAY]);
  await view.getByText("Days with notes in the last week: 2.").waitFor();
  const links = await view.getByRole("link").allInnerTexts();
  assert.deepEqual(links, [`Said on ${TODAY}`, "Said on 2026-01-05"]);
  const from = "2026-01-01";
  assert.deepEqual(mine.asked("activity.get")[0]?.args, { of: { doc: DOC }, from });
});

test("a recording keeps playing while another day is written", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await noting(mine, ["2026-01-05"]);
  await view.locator("audio").waitFor({ state: "attached" });
  const player = await view.locator("audio").elementHandle();
  await told(mine, view, listed(["2026-01-05", TODAY], "p2"));
  await view.getByText(`Said on ${TODAY}`).waitFor();
  assert.ok(await player?.evaluate((one) => one.isConnected));
});

test("docs.draw refused as changed leaves the days as they were, until Tisty tells them again", async (t) => {
  let isStale = false;
  const drawing = {
    ...answers,
    "docs.draw": (asked: Parameters<(typeof answers)["docs.draw"]>[0]) =>
      isStale ? refuses("changed", { print: "p3" })() : answers["docs.draw"](asked),
  };
  const mine = await tisty(t, { answers: drawing });
  const view = await noting(mine, ["2026-01-05"]);
  await view.getByText("Said on 2026-01-05").waitFor();
  isStale = true;
  await told(mine, view, listed([TODAY], "p2"));
  await eventually(() => mine.asked("docs.draw").length === 2, "it is drawn again");
  await view.getByText("Said on 2026-01-05").waitFor();
  assert.equal(await view.getByRole("alert").count(), 0);
});

test("docs.draw denied: it says why, and a note can still be written", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "docs.draw": refuses("denied") } });
  const view = await noting(mine, [TODAY]);
  await view.getByRole("alert").getByText(DENIED).waitFor();
  assert.ok(await view.getByRole("textbox", { name: NOTE }).isEditable());
});

test("docs.openLink: a link is opened by its number, and a no changes nothing", async (t) => {
  for (const without of [[], ["ui.open"]]) {
    const mine = await tisty(t, { without, answers });
    const view = await noting(mine, [TODAY]);
    await view.getByRole("link").click();
    await eventually(() => mine.asked("docs.openLink").length === 1, "it is asked for");
    assert.deepEqual(mine.asked("docs.openLink")[0]?.args, { id: DOC, print: "p1", link: 7 });
    assert.equal(await view.getByRole("alert").count(), 0);
  }
});

test("a note is held for a day that is not there yet, and saved with its last words", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await noting(mine);
  await view.getByText("You have no notes yet.").waitFor();
  const field = view.getByRole("textbox", { name: NOTE });
  await field.fill("A walk");
  await press(view, "Save");
  await eventually(() => mine.asked("drafts.save").length === 1, "it is saved");
  assert.deepEqual(mine.asked("drafts.hold")[0]?.args, { to: { kind: KIND }, text: "A walk" });
  await eventually(async () => (await field.inputValue()) === "", "there is room for another");
});

for (const answer of ["waiting", "declined"] as const) {
  test(`a note whose save is ${answer} stays written`, async (t) => {
    const kept = { ...answers["drafts.save"], answer };
    const mine = await tisty(t, { answers: { ...answers, "drafts.save": kept } });
    const view = await noting(mine);
    const field = view.getByRole("textbox", { name: NOTE });
    await field.fill("A walk");
    await press(view, "Save");
    await eventually(() => mine.asked("drafts.save")[0]?.refused === null, "Tisty answers");
    await eventually(() => field.isEditable(), "it can be written again");
    assert.equal(await field.inputValue(), "A walk");
  });
}

test("a recording goes under what is written", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await noting(mine);
  const field = view.getByRole("textbox", { name: NOTE });
  await field.fill("A walk");
  await press(view, "Add a recording");
  await eventually(() => mine.asked("drafts.hold").length === 2, "it is held");
  assert.equal(await field.inputValue(), "A walk\n\n![](walk.mp3)\n\n");
  const args = { name: "walk.mp3", from: { place: "file" } };
  assert.deepEqual(mine.asked("files.add")[0]?.args, args);
});

test("choosing no recording changes nothing", async (t) => {
  const none = { answer: "declined", items: [] } as const;
  const mine = await tisty(t, { answers: { ...answers, "places.ask": none } });
  const view = await noting(mine);
  await press(view, "Add a recording");
  await eventually(() => mine.asked("places.ask").length === 1, "it is asked for");
  assert.equal(await view.getByRole("alert").count(), 0);
  assert.equal(mine.asked("files.add").length, 0);
});

for (const permission of ["files.pick", "files.add"]) {
  test(`without ${permission} no recording is added, and a note is saved all the same`, async (t) => {
    const mine = await tisty(t, { without: [permission], answers });
    const view = await noting(mine);
    await press(view, "Add a recording");
    await view.getByRole("alert").getByText(DENIED).waitFor();
    await view.getByRole("textbox", { name: NOTE }).fill("A walk");
    await press(view, "Save");
    await eventually(() => mine.asked("drafts.save")[0]?.refused === null, "it is saved");
  });
}

test("without activity.read only the count of days is missing", async (t) => {
  const mine = await tisty(t, { without: ["activity.read"], answers });
  const view = await noting(mine, [TODAY]);
  await view.getByText(`Said on ${TODAY}`).waitFor();
  await eventually(() => mine.asked("activity.get")[0]?.refused === "denied", "Tisty says no");
  assert.equal(await view.getByText("Days with notes").count(), 0);
  assert.equal(await view.getByRole("alert").count(), 0);
});

test("without docs.write the days still show, and writing says why it cannot", async (t) => {
  const mine = await tisty(t, { without: ["docs.write"], answers });
  const view = await noting(mine, [TODAY]);
  await view.getByText(`Said on ${TODAY}`).waitFor();
  assert.equal(await view.getByRole("alert").count(), 0);
  assert.equal(mine.asked("drafts.get")[0]?.refused, "denied");
  await view.getByRole("textbox", { name: NOTE }).fill("A walk");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  assert.equal(mine.asked("drafts.hold")[0]?.refused, "denied");
});

test("what was left without saving comes back, and may be let go", async (t) => {
  const items = [draft("Mine"), draft("Of something else", "voice-notes/other")];
  const mine = await tisty(t, { answers: { ...answers, "drafts.get": { items, next: null } } });
  const view = await noting(mine);
  const field = view.getByRole("textbox", { name: NOTE });
  assert.equal(await field.inputValue(), "Mine");
  await press(view, "Discard");
  await eventually(() => mine.asked("drafts.drop").length === 1, "it is let go");
  assert.deepEqual(mine.asked("drafts.drop")[0]?.args, { draft: "d1" });
  await eventually(async () => (await field.inputValue()) === "", "the field is empty");
});

for (const [method, name] of [
  ["drafts.save", "Save"],
  ["drafts.drop", "Discard"],
] as const) {
  test(`${method} denied: it says why, and what was written stays`, async (t) => {
    const mine = await tisty(t, { answers: { ...answers, [method]: refuses("denied") } });
    const view = await noting(mine);
    const field = view.getByRole("textbox", { name: NOTE });
    await field.fill("A walk");
    await press(view, name);
    await view.getByRole("alert").getByText(DENIED).waitFor();
    await told(mine, view, listed([TODAY], "p2"));
    await view.getByText(`Said on ${TODAY}`).waitFor();
    assert.equal(await view.getByRole("alert").count(), 1);
    assert.equal(await field.inputValue(), "A walk");
  });
}

test("a note that has to wait says so", async (t) => {
  const waiting = { ...settled, answer: "waiting", review: "r1" } as const;
  const mine = await tisty(t, { answers: { ...answers, "drafts.save": waiting } });
  const view = await noting(mine);
  await view.getByRole("textbox", { name: NOTE }).fill("A walk");
  await press(view, "Save");
  await view.getByRole("status").getByText("waits for you to decide").waitFor();
});

test("one that turns read only can no longer be written", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await noting(mine);
  const sheet = { doc: DOC, title: null, pageOfTitle: null, today: TODAY, writable: false };
  await mine.ask(view, "sheet.changed", sheet);
  assert.equal(await view.getByRole("textbox", { name: NOTE }).isEditable(), false);
  assert.ok(await view.getByRole("button", { name: "Add a recording" }).isDisabled());
});

test("docs.listEntries denied: it says why, and a note can still be written", async (t) => {
  const mine = await tisty(t, { without: ["docs.read"], answers });
  const view = await mine.open("sheet.html", { sheet: { doc: DOC, today: TODAY, writable: true } });
  await view.getByRole("alert").getByText(DENIED).waitFor();
  assert.ok(await view.getByRole("textbox", { name: NOTE }).isEditable());
});
