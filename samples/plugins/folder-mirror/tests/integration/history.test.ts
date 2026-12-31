import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { answers, card, DOC, mirroring, press, target } from "../mirror.ts";

const DENIED = "What Tisty says of denied";
const NEW_FILE = card({ of: null }, "New.md");

test("history.list and history.restore answered: versions show, and Tisty is asked to go back", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await mirroring(mine, [target()], [card(), NEW_FILE]);
  assert.equal(await view.getByRole("button", { name: "Earlier versions" }).count(), 1);
  await press(view, "Earlier versions");
  await view.getByText("Before the trip").waitFor();
  assert.deepEqual(mine.asked("history.list")[0]?.args, { of: { doc: DOC } });
  await view.getByRole("button", { name: "Go back to this one" }).last().click();
  await eventually(() => mine.asked("history.list").length === 2, "they are read again");
  assert.deepEqual(mine.asked("history.restore")[0]?.args, { of: { doc: DOC, version: "v1" } });
  await press(view, "Earlier versions");
  await view.getByText("Before the trip").waitFor({ state: "detached" });
});

test("one with no earlier versions says so", async (t) => {
  const none = { items: [], next: null };
  const mine = await tisty(t, { answers: { ...answers, "history.list": none } });
  const view = await mirroring(mine, [target()], [card()]);
  await press(view, "Earlier versions");
  await view.getByText("There are no earlier versions of it.").waitFor();
});

test("without history.read no version is offered, and the mirror does all the rest", async (t) => {
  const mine = await tisty(t, { without: ["history.read"], answers });
  const behind = card({ state: "to-write", may: ["run", "pause", "drop"] });
  const view = await mirroring(mine, [target()], [behind]);
  await view.getByText("Trip.md").waitFor();
  assert.equal(await view.getByRole("button", { name: "Earlier versions" }).count(), 0);
  await press(view, "Bring up to date");
  await view.getByRole("status").getByText("Every file is up to date.").waitFor();
  await press(view, "Pause");
  await press(view, "Stop");
  await eventually(() => mine.asked("mirror.drop").length === 1, "it stops");
  assert.equal(mine.asked("history.list").length, 0);
});

test("without history.restore the versions show, and none can be gone back to", async (t) => {
  const mine = await tisty(t, { without: ["history.restore"], answers });
  const view = await mirroring(mine, [target()], [card()]);
  await press(view, "Earlier versions");
  await view.getByText("Before the trip").waitFor();
  assert.equal(await view.getByRole("button", { name: "Go back to this one" }).count(), 0);
});

test("history.list denied: it says why, and the file still shows", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "history.list": refuses("denied") } });
  const view = await mirroring(mine, [target()], [card()]);
  await press(view, "Earlier versions");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  await view.getByText("Trip.md").waitFor();
});

test("history.restore denied: it says why, and the versions still show", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "history.restore": refuses("denied") } });
  const view = await mirroring(mine, [target()], [card()]);
  await press(view, "Earlier versions");
  await view.getByRole("button", { name: "Go back to this one" }).first().click();
  await view.getByRole("alert").getByText(DENIED).waitFor();
  await view.getByText("Before the trip").waitFor();
});
