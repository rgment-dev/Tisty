import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { answers, card, FOLDER, mirroring, press, target } from "../mirror.ts";

const DENIED = "What Tisty says of denied";
const WAITING = card({ review: "r1", said: "It waits for you", state: "waiting" }, "Home.md");

test("mirror.set answered: it asks for one way out, with a file for each document", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await mirroring(mine, [target()], []);
  await view.getByText("The files go in “Notes”.").waitFor();
  await press(view, "Start");
  await eventually(() => mine.asked("mirror.set").length === 1, "it is asked for");
  const to = [{ place: "notes", path: "{title}.md" }];
  assert.deepEqual(mine.asked("mirror.set")[0]?.args, {
    mirrors: [{ mirror: "folder", from: { every: { folder: FOLDER } }, to, way: "out" }],
  });
  await view.getByRole("status").getByText("It has started").waitFor();
});

test("one that waits for the person's yes says so", async (t) => {
  const waiting = { ...answers["mirror.set"], answer: "waiting" } as const;
  const mine = await tisty(t, { answers: { ...answers, "mirror.set": waiting } });
  const view = await mirroring(mine, [target()], []);
  await press(view, "Start");
  await view.getByRole("status").getByText("Something waits for you to decide.").waitFor();
});

test("a person who says no to it finds everything as it was", async (t) => {
  const no = { answer: "declined", mirrors: [], changes: [], more: false } as const;
  const mine = await tisty(t, { answers: { ...answers, "mirror.set": no } });
  const view = await mirroring(mine, [target()], []);
  await press(view, "Start");
  await eventually(() => mine.asked("mirror.set").length === 1, "it is asked for");
  await view.getByRole("button", { name: "Start" }).waitFor();
  assert.equal(await view.getByRole("alert").count(), 0);
  assert.equal(await view.getByRole("status").count(), 0);
});

test("without its two folders it cannot start, and says which one is missing", async (t) => {
  let folder: string | null = null;
  const mine = await tisty(t, { answers: { ...answers, "settings.get": () => ({ folder }) } });
  const view = await mirroring(mine, [], []);
  await view.getByText("Choose the folder of Tisty to copy.").waitFor();
  assert.ok(await view.getByRole("button", { name: "Start" }).isDisabled());
  await press(view, "Choose the folder of Tisty");
  await eventually(() => mine.asked("ui.open").length === 1, "the settings open");
  assert.deepEqual(mine.asked("ui.open")[0]?.args, { kind: "settings" });
  folder = FOLDER;
  await mine.ask(view, "settings.changed", {});
  await view.getByText("Choose where to write the files.").waitFor();
  await press(view, "Choose where to write");
  await eventually(() => mine.asked("places.ask").length === 1, "the folder is asked for");
  assert.deepEqual(mine.asked("places.ask")[0]?.args, { kind: "folder", uses: ["out"] });
  await mine.change(view, "places.list", { items: [target()], next: null });
  assert.ok(await view.getByRole("button", { name: "Start" }).isEnabled());
});

test("a folder chosen on another computer is asked for by its name", async (t) => {
  const mine = await tisty(t, { answers });
  const cards = [card({ state: "no-place", may: ["place", "drop"] })];
  const view = await mirroring(mine, [target({ state: "unset" })], cards);
  await view.getByText("Say where “Notes” goes on this computer.").waitFor();
  await press(view, "Change where to write");
  await eventually(() => mine.asked("places.ask").length === 1, "it is asked for");
  assert.deepEqual(mine.asked("places.ask")[0]?.args, {
    kind: "folder",
    uses: ["out"],
    place: "notes",
  });
});

test("mirror.run answered: it says if all is up to date or something waits", async (t) => {
  let answer: "done" | "waiting" = "done";
  const run = () => ({ answer, changes: [], more: false });
  const mine = await tisty(t, { answers: { ...answers, "mirror.run": run } });
  const view = await mirroring(mine, [target()], [card()]);
  await press(view, "Bring up to date");
  await view.getByRole("status").getByText("Every file is up to date.").waitFor();
  answer = "waiting";
  await press(view, "Bring up to date");
  await view.getByRole("status").getByText("Something waits for you to decide.").waitFor();
});

test("mirror.pause answered: it pauses, and goes on again", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await mirroring(mine, [target()], [card()]);
  await press(view, "Pause");
  await eventually(() => mine.asked("mirror.pause").length === 1, "it is paused");
  await mine.change(view, "mirror.list", {
    items: [card({ state: "paused", said: "Paused" })],
    next: null,
  });
  await press(view, "Go on");
  await eventually(() => mine.asked("mirror.pause").length === 2, "it goes on");
  const sent = mine.asked("mirror.pause").map(({ args }) => args);
  assert.deepEqual(sent, [{ paused: true }, { paused: false }]);
});

test("mirror.drop answered: it stops, and its files are not asked to go", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await mirroring(mine, [target()], [card(), card({}, "Home.md")]);
  await press(view, "Stop");
  await eventually(() => mine.asked("mirror.drop").length === 1, "it stops");
  assert.deepEqual(mine.asked("mirror.drop")[0]?.args, { mirror: "folder" });
});

for (const [method, name] of [
  ["mirror.set", "Start"],
  ["mirror.run", "Bring up to date"],
  ["mirror.pause", "Pause"],
  ["mirror.drop", "Stop"],
] as const) {
  test(`${method} denied: it says why, and the files still show`, async (t) => {
    const mine = await tisty(t, { answers: { ...answers, [method]: refuses("denied") } });
    const view = await mirroring(mine, [target()], method === "mirror.set" ? [] : [card()]);
    await press(view, name);
    await view.getByRole("alert").getByText(DENIED).waitFor();
    assert.equal(await view.getByText("Trip.md").count(), method === "mirror.set" ? 0 : 1);
  });
}

test("reviews.open answered: what waits is shown to the person by Tisty", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await mirroring(mine, [target()], [card(), WAITING]);
  await view.getByText("It waits for you").waitFor();
  await press(view, "Decide");
  await eventually(() => mine.asked("reviews.open").length === 1, "it is shown");
  assert.deepEqual(mine.asked("reviews.open")[0]?.args, { review: "r1" });
});

test("without reviews.read only deciding from here says why it cannot", async (t) => {
  const mine = await tisty(t, { without: ["reviews.read"], answers });
  const view = await mirroring(mine, [target()], [WAITING]);
  await press(view, "Decide");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  await press(view, "Bring up to date");
  await view.getByRole("status").getByText("Every file is up to date.").waitFor();
});

test("places.ask, settings.get and ui.open denied: the view stays, and says why when there is a why", async (t) => {
  const shut = { "places.ask": refuses("denied"), "settings.get": refuses("denied") };
  const mine = await tisty(t, { without: ["ui.open"], answers: { ...answers, ...shut } });
  const view = await mirroring(mine, [target()], []);
  await view.getByText("Choose the folder of Tisty to copy.").waitFor();
  await view.getByRole("alert").getByText(DENIED).waitFor();
  await press(view, "Choose the folder of Tisty");
  await eventually(() => mine.asked("ui.open")[0]?.refused === "denied", "Tisty says no");
  await press(view, "Change where to write");
  await view.getByRole("alert").getByText(DENIED).waitFor();
});

test("mirror.list denied: it says why, and the folders still show", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "mirror.list": refuses("denied") } });
  const view = await mine.open("view.html");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  await view.getByRole("button", { name: "Choose where to write" }).waitFor();
});

test("one with nothing in it yet says so, and can still be stopped", async (t) => {
  const said = "There is nothing in the folder yet";
  const empty = card({ of: null, ends: [], said, may: ["pause", "drop"] });
  const mine = await tisty(t, { answers: answers });
  const view = await mirroring(mine, [target()], [empty]);
  await view.getByText(said).waitFor();
  assert.equal(await view.getByRole("listitem").count(), 0);
  await view.getByRole("button", { name: "Pause" }).waitFor();
  assert.equal(await view.getByRole("button", { name: "Start" }).count(), 0);
  await press(view, "Stop");
  await eventually(() => mine.asked("mirror.drop").length === 1, "it stops");
});
