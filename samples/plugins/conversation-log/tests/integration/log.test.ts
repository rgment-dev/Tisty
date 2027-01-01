import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { answers, card, DOC, line, press, source, unnamed } from "../log.ts";

const DENIED = "What Tisty says of denied";

test("mirror.shape: Tisty gives a piece with no view open, and gets Markdown", async (t) => {
  const mine = await tisty(t, { answers });
  const index = await mine.open("index.html", { page: "main" });
  const shaped = await mine.ask(index, "mirror.shape", {
    mirror: "conversations",
    of: { place: "logs", file: "2026/trip.jsonl" },
    text: `${line("user", "Hello")}\n${line("assistant", "Hi")}\n`,
    into: "markdown",
  });
  const items = [{ key: null, text: "> Hello\n\nHi\n\n", fields: {} }];
  assert.deepEqual(shaped.value, { items });
  assert.equal(mine.calls.length, 0);
});

test("mirror.set answered: the files come in, cut only at the end of a line", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await mine.open("view.html");
  await view.getByText("They come from “Logs”.").waitFor();
  await press(view, "Bring them");
  await view.getByRole("status").getByText("They are coming").waitFor();
  assert.deepEqual(mine.asked("mirror.set")[0]?.args, {
    mirrors: [
      {
        mirror: "conversations",
        from: { things: [{ place: "logs" }] },
        way: "in",
        shaped: true,
        cut: { lines: true },
      },
    ],
  });
});

for (const [answer, status] of [
  ["waiting", 1],
  ["declined", 0],
] as const) {
  test(`mirror.set ${answer}: it says so only when something waits`, async (t) => {
    const set = { ...answers["mirror.set"], answer };
    const mine = await tisty(t, { answers: { ...answers, "mirror.set": set } });
    const view = await mine.open("view.html");
    await press(view, "Bring them");
    await eventually(() => mine.asked("mirror.set").length === 1, "it is asked for");
    await eventually(async () => (await view.getByRole("status").count()) === status, answer);
    assert.equal(await view.getByRole("alert").count(), 0);
  });
}

test("places.ask answered: a folder is asked for, and one of another computer by its name", async (t) => {
  const none = { items: [], next: null };
  const mine = await tisty(t, { answers: { ...answers, "places.list": none } });
  const view = await mine.open("view.html");
  await view.getByText("Choose the folder where the conversations are.").waitFor();
  assert.ok(await view.getByRole("button", { name: "Bring them" }).isDisabled());
  await press(view, "Choose the folder");
  await eventually(() => mine.asked("places.ask").length === 1, "it is asked for");
  await mine.change(view, "places.list", { items: [source({ state: "unset" })], next: null });
  await view.getByText("Say where “Logs” is on this computer.").waitFor();
  await press(view, "Change the folder");
  await eventually(() => mine.asked("places.ask").length === 2, "it is asked for again");
  const asked = { kind: "folder", uses: ["in"], endings: ["jsonl"] };
  assert.deepEqual(
    mine.asked("places.ask").map(({ args }) => args),
    [asked, { ...asked, place: "logs" }],
  );
});

test("places.ask answered: on another computer the mirror names the folder to say where it is", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await mine.open("view.html");
  await mine.change(view, "places.list", { items: [], next: null });
  const items = [card({ state: "unplaced", may: ["place", "pause", "drop"] })];
  await mine.change(view, "mirror.list", { items, next: null });
  await press(view, "Choose the folder");
  await eventually(() => mine.asked("places.ask").length === 1, "it is asked for");
  const args = mine.asked("places.ask")[0]?.args as { place?: string } | undefined;
  assert.equal(args?.place, "logs");
});

test("one that came is opened, and one that is only a file cannot be", async (t) => {
  for (const without of [[], ["ui.open"]]) {
    const mine = await tisty(t, { without, answers });
    const view = await mine.open("view.html");
    const items = [card(), card({ of: null, said: "It waits for you" }, "home.jsonl")];
    await mine.change(view, "mirror.list", { items, next: null });
    assert.ok(await view.getByRole("button", { name: "home" }).isDisabled());
    await press(view, "trip");
    await eventually(() => mine.asked("ui.open").length === 1, "it is asked for");
    assert.deepEqual(mine.asked("ui.open")[0]?.args, { kind: "doc", id: DOC });
    assert.equal(await view.getByRole("alert").count(), 0);
  }
});

test("without docs.read it counts the conversations and still stops them", async (t) => {
  const list = {
    items: [unnamed("a.md"), unnamed("b.md"), { ...unnamed("c.md"), of: null }],
    next: null,
  };
  const mine = await tisty(t, {
    without: ["docs.read"],
    answers: { ...answers, "mirror.list": list },
  });
  const view = await mine.open("view.html");
  await view.getByText("2 conversations came.").waitFor();
  assert.equal(await view.getByRole("listitem").count(), 0);
  await press(view, "Stop");
  await eventually(() => mine.asked("mirror.drop").length === 1, "it stops");
});

test("mirror.drop answered: it stops, and no file is asked to go", async (t) => {
  const list = { items: [card()], next: null };
  const mine = await tisty(t, { answers: { ...answers, "mirror.list": list } });
  const view = await mine.open("view.html");
  await press(view, "Stop");
  await eventually(() => mine.asked("mirror.drop").length === 1, "it stops");
  assert.deepEqual(mine.asked("mirror.drop")[0]?.args, { mirror: "conversations" });
});

for (const [method, name] of [
  ["places.ask", "Change the folder"],
  ["mirror.set", "Bring them"],
  ["mirror.drop", "Stop"],
] as const) {
  test(`${method} denied: it says why`, async (t) => {
    const items = method === "mirror.drop" ? [card()] : [];
    const shut = { "mirror.list": { items, next: null }, [method]: refuses("denied") };
    const mine = await tisty(t, { answers: { ...answers, ...shut } });
    const view = await mine.open("view.html");
    await press(view, name);
    await view.getByRole("alert").getByText(DENIED).waitFor();
  });
}

test("mirror.list denied: it says why, and the folder still shows", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "mirror.list": refuses("denied") } });
  const view = await mine.open("view.html");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  await view.getByRole("button", { name: "Change the folder" }).waitFor();
  assert.equal(await view.getByRole("button", { name: "Bring them" }).count(), 0);
});

test("one with nothing in it yet says so, and can still be stopped", async (t) => {
  const said = "There is nothing in the folder yet";
  const empty = card({ of: null, ends: [], said, may: ["pause", "drop"] });
  const mine = await tisty(t, {
    answers: { ...answers, "mirror.list": { items: [empty], next: null } },
  });
  const view = await mine.open("view.html");
  await view.getByText(said).waitFor();
  assert.equal(await view.getByRole("listitem").count(), 0);
  assert.equal(await view.getByRole("button", { name: "Bring them" }).count(), 0);
  await press(view, "Stop");
  await eventually(() => mine.asked("mirror.drop").length === 1, "it stops");
});

test("allowed to read documents, one with no file yet says why, and asks for nothing", async (t) => {
  const said = "Its folder is yet to be chosen here";
  const items = [{ ...unnamed("a.md"), said }, card({ of: { doc: "b.md" }, ends: [], said })];
  const mine = await tisty(t, { answers: { ...answers, "mirror.list": { items, next: null } } });
  const view = await mine.open("view.html");
  await view.getByText(said).waitFor();
  assert.equal(await view.getByText("Let the plugin read").count(), 0);
});

test("one set on another computer says what it waits for, and is asked for here with the same", async (t) => {
  const said = "It waits for your yes on this computer";
  const items = [{ ...unnamed("a.md"), of: null, said, may: ["set", "pause", "drop"] as const }];
  const places = {
    items: [source(), source({ place: "other", state: "missing" })],
    next: null,
  };
  const mine = await tisty(t, {
    answers: { ...answers, "places.list": places, "mirror.list": { items, next: null } },
  });
  const view = await mine.open("view.html");
  await view.getByText(said).waitFor();
  await press(view, "Bring them");
  await eventually(() => mine.asked("mirror.set").length === 1, "it is asked for");
  const args = mine.asked("mirror.set")[0]?.args as { mirrors: { from: unknown }[] } | undefined;
  assert.deepEqual(args?.mirrors[0]?.from, { things: [{ place: "logs" }] });
});
