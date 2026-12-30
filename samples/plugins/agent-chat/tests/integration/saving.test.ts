import assert from "node:assert/strict";
import { test } from "node:test";
import type { MirrorCard } from "tisty-api";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { answers, press, reading, said, TALK, talking } from "../talk.ts";

const HELLO = reading([said("1", "Hello")]);
const SAVE = "Save as a document";
const SAVED = "It is saved as a document, and what is said next is added to it.";

const KEPT: MirrorCard = {
  mirror: "chat",
  of: { talk: TALK },
  way: "in",
  state: "in-step",
  said: "Up to date",
  may: [],
  review: null,
  new: false,
  ends: [],
};

test("mirror.set answered: it asks for one way in, and leaves the folder to the person", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await talking(mine, HELLO);
  await press(view, SAVE);
  await view.getByText(SAVED).waitFor();
  assert.deepEqual(mine.asked("mirror.set")[0]?.args, {
    mirrors: [{ from: { things: [{ talk: TALK }] }, way: "in" }],
  });
  assert.equal(await view.getByRole("button", { name: SAVE }).count(), 0);
});

test("mirror.set declined: nothing is said to be saved, and it may be asked again", async (t) => {
  const no = { answer: "declined", mirrors: [], changes: [], more: false } as const;
  const mine = await tisty(t, { answers: { ...answers, "mirror.set": no } });
  const view = await talking(mine, HELLO);
  await press(view, SAVE);
  await eventually(() => mine.asked("mirror.set").length === 1, "it is asked for");
  await view.getByRole("button", { name: SAVE }).waitFor();
  assert.equal(await view.getByText(SAVED).count(), 0);
  assert.equal(await view.getByRole("alert").count(), 0);
});

test("without mirror.in it still talks: only saving says why it cannot", async (t) => {
  const mine = await tisty(t, { without: ["mirror.in"], answers });
  const view = await talking(mine, HELLO);
  await view.getByRole("button", { name: SAVE }).waitFor();
  assert.equal(mine.asked("mirror.list")[0]?.refused, "denied");
  assert.equal(await view.getByRole("alert").count(), 0);
  await press(view, SAVE);
  await view.getByRole("alert").getByText("What Tisty says of denied").waitFor();
  assert.equal(mine.asked("mirror.set")[0]?.refused, "denied");
  await press(view, "Quote");
  await eventually(() => mine.asked("talks.fill")[0]?.refused === null, "it still quotes");
  assert.equal(await view.getByRole("alert").count(), 0);
});

test("mirror.list answered: one already saved is not offered again", async (t) => {
  const items = [KEPT];
  const mine = await tisty(t, { answers: { ...answers, "mirror.list": { items, next: null } } });
  const view = await talking(mine, HELLO);
  await view.getByText(SAVED).waitFor();
  assert.deepEqual(mine.asked("mirror.list")[0]?.args, { of: { talk: TALK } });
  assert.equal(await view.getByRole("button", { name: SAVE }).count(), 0);
});

test("mirror.list refused for another reason: it says why, and offers no second copy", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "mirror.list": refuses("failed") } });
  const view = await talking(mine, HELLO);
  await view.getByRole("alert").getByText("What Tisty says of failed").waitFor();
  await view.getByText("Hello").waitFor();
  assert.equal(await view.getByRole("button", { name: SAVE }).count(), 0);
});
