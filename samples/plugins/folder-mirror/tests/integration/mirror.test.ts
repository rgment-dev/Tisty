import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { answers, card, FOLDER, mirroring, press, target, unnamed, whole } from "../mirror.ts";

const DENIED = "What Tisty says of denied";
const BEHIND = card({ state: "to-write", may: ["run", "pause", "drop"] });
const WAITING = card({ review: "r1", said: "It waits for you", state: "waiting" }, "Home.md");

test("mirror.set answered: it asks for both ways, with a file for each document and a document for each file", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await mirroring(mine, [target()], []);
  await view.getByText("The files are in “Notes”.").waitFor();
  await press(view, "Start");
  await eventually(() => mine.asked("mirror.set").length === 1, "it is asked for");
  const to = [{ place: "notes", path: "{title}.md" }];
  assert.deepEqual(mine.asked("mirror.set")[0]?.args, {
    mirrors: [
      { mirror: "folder", from: { things: [{ folder: FOLDER }] }, to, way: "both", new: true },
    ],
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
  await view.getByText("Choose the folder of Tisty to keep in step.").waitFor();
  assert.ok(await view.getByRole("button", { name: "Start" }).isDisabled());
  await press(view, "Choose the folder of Tisty");
  await eventually(() => mine.asked("ui.open").length === 1, "the settings open");
  assert.deepEqual(mine.asked("ui.open")[0]?.args, { kind: "settings" });
  folder = FOLDER;
  await mine.ask(view, "settings.changed", {});
  await view.getByText("Choose the folder of this computer.").waitFor();
  await press(view, "Choose the folder of the computer");
  await eventually(() => mine.asked("places.ask").length === 1, "the folder is asked for");
  assert.deepEqual(mine.asked("places.ask")[0]?.args, { kind: "folder", uses: ["in", "out"] });
  await mine.change(view, "places.list", { items: [target()], next: null });
  assert.ok(await view.getByRole("button", { name: "Start" }).isEnabled());
});

test("a folder chosen on another computer is asked for by its name", async (t) => {
  const mine = await tisty(t, { answers });
  const cards = [card({ state: "unplaced", may: ["place", "pause", "drop"] })];
  const view = await mirroring(mine, [], cards);
  await press(view, "Choose the folder of the computer");
  await eventually(() => mine.asked("places.ask").length === 1, "it is asked for");
  assert.deepEqual(mine.asked("places.ask")[0]?.args, {
    kind: "folder",
    uses: ["in", "out"],
    place: "notes",
  });
});

test("mirror.run answered: it says if all is up to date or something waits", async (t) => {
  let answer: "done" | "waiting" = "done";
  const run = () => ({ answer, changes: [], more: false });
  const mine = await tisty(t, { answers: { ...answers, "mirror.run": run } });
  const view = await mirroring(mine, [target()], [BEHIND]);
  await press(view, "Bring up to date");
  await view.getByRole("status").getByText("Every file is up to date.").waitFor();
  assert.deepEqual(mine.asked("mirror.run")[0]?.args, { mirror: "folder" });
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
    items: [
      card({ state: "shared", paused: [whole("plugin")] }),
      card({ state: "paused", said: "Paused", paused: [whole("plugin")] }, "Home.md"),
    ],
    next: null,
  });
  await press(view, "Go on");
  await eventually(() => mine.asked("mirror.pause").length === 2, "it goes on");
  const sent = mine.asked("mirror.pause").map(({ args }) => args);
  assert.deepEqual(sent, [
    { mirror: "folder", paused: true },
    { mirror: "folder", paused: false },
  ]);
});

test("what the person paused is not offered to go on, and can still be stopped", async (t) => {
  const mine = await tisty(t, { answers });
  const paused = card({ state: "paused", said: "You paused it", paused: [whole("person")] });
  const view = await mirroring(mine, [target()], [paused]);
  await view.getByText("You paused it").waitFor();
  await view.getByRole("button", { name: "Stop" }).waitFor();
  assert.equal(await view.getByRole("button", { name: /Go on|Pause/ }).count(), 0);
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
    const view = await mirroring(mine, [target()], method === "mirror.set" ? [] : [BEHIND]);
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

test("reviews.open denied: it says why, and the file still shows", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "reviews.open": refuses("denied") } });
  const view = await mirroring(mine, [target()], [WAITING]);
  await press(view, "Decide");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  await view.getByText("Home.md").waitFor();
});

test("without docs.read it counts the documents, names no file and does all the rest", async (t) => {
  const mine = await tisty(t, { without: ["docs.read"], answers });
  const view = await mirroring(
    mine,
    [target()],
    [
      { ...unnamed("a.md"), may: ["run", "drop"] },
      unnamed("b.md"),
      { ...unnamed("c.md"), of: null },
    ],
  );
  await view.getByText("2 documents go there.").waitFor();
  assert.equal(await view.getByRole("listitem").count(), 0);
  await press(view, "Bring up to date");
  await view.getByRole("status").getByText("Every file is up to date.").waitFor();
  await press(view, "Stop");
  await eventually(() => mine.asked("mirror.drop").length === 1, "it stops");
});

test("places.ask, settings.get and ui.open denied: the view stays, and says why when there is a why", async (t) => {
  const shut = { "places.ask": refuses("denied"), "settings.get": refuses("denied") };
  const without = ["ui.open", "history.restore"];
  const mine = await tisty(t, { without, answers: { ...answers, ...shut } });
  const view = await mirroring(mine, [target()], []);
  await view.getByText("Choose the folder of Tisty to keep in step.").waitFor();
  await view.getByRole("alert").getByText(DENIED).waitFor();
  await press(view, "Choose the folder of Tisty");
  await eventually(() => mine.asked("ui.open")[0]?.refused === "denied", "Tisty says no");
  await press(view, "Change the folder of the computer");
  await view.getByRole("alert").getByText(DENIED).waitFor();
});

test("mirror.list denied: it says why, and the folders still show", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "mirror.list": refuses("denied") } });
  const view = await mine.open("view.html");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  await view.getByRole("button", { name: "Choose the folder of the computer" }).waitFor();
  assert.equal(await view.getByRole("button", { name: "Start" }).count(), 0);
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

test("allowed to read documents, one with no file yet says why, and asks for nothing", async (t) => {
  const said = "Its folder is yet to be chosen here";
  const items = [{ ...unnamed("a.md"), said }, card({ of: { doc: "b.md" }, ends: [], said })];
  const mine = await tisty(t, { answers });
  const view = await mirroring(mine, [target({ state: "unset" })], items);
  await view.getByText(said).waitFor();
  assert.equal(await view.getByText("Let the plugin read").count(), 0);
});

test("mirror.run declined: nothing is told as up to date", async (t) => {
  const run = { answer: "declined", changes: [], more: false } as const;
  const mine = await tisty(t, { answers: { ...answers, "mirror.run": run } });
  const view = await mirroring(mine, [target()], [BEHIND]);
  await press(view, "Bring up to date");
  await eventually(() => mine.asked("mirror.run").length === 1, "it is asked for");
  await view.getByText("Trip.md").waitFor();
  assert.equal(await view.getByRole("status").count(), 0);
});

test("one set on another computer says what it waits for, and is asked for here with its folder", async (t) => {
  const said = "It waits for your yes on this computer";
  const waits = { ...unnamed("a.md"), of: null, said, may: ["set", "pause", "drop"] as const };
  const mine = await tisty(t, { answers });
  const view = await mirroring(
    mine,
    [target(), target({ place: "other", state: "missing" })],
    [waits],
  );
  await view.getByText(said).waitFor();
  await press(view, "Start");
  await eventually(() => mine.asked("mirror.set").length === 1, "it is asked for");
  const args = mine.asked("mirror.set")[0]?.args as { mirrors: { to: unknown }[] } | undefined;
  assert.deepEqual(args?.mirrors[0]?.to, [{ place: "notes", path: "{title}.md" }]);
});

test("where its folder of Tisty is not chosen yet, one set on another computer asks for it first", async (t) => {
  const waits = { ...unnamed("a.md"), of: null, may: ["set", "drop"] as const };
  const mine = await tisty(t, { answers: { ...answers, "settings.get": { folder: null } } });
  const view = await mirroring(mine, [target()], [waits]);
  await view.getByRole("button", { name: "Choose the folder of Tisty" }).waitFor();
  assert.ok(await view.getByRole("button", { name: "Start" }).isDisabled());
});
