import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { answers, card, changed, DOC, press, reading, said, TALK, TASK } from "../talk.ts";

const BESIDE = { kind: "view", id: "chat", beside: true };

for (const thing of [{ doc: DOC }, { task: TASK }]) {
  test(`from the menu of a ${Object.keys(thing)[0]}, the conversation is about it and shows beside`, async (t) => {
    const mine = await tisty(t, { answers });
    assert.ok(await mine.command("talk", thing));
    assert.deepEqual(mine.asked("talks.open")[0]?.args, { of: thing });
    await eventually(() => mine.asked("ui.open").length === 1, "the view is shown");
    assert.deepEqual(mine.asked("ui.open")[0]?.args, BESIDE);
  });
}

test("without docs.read Tisty tells no document, and it talks about nothing in particular", async (t) => {
  const mine = await tisty(t, { without: ["docs.read", "tasks.read"], answers });
  assert.ok(await mine.command("talk"));
  assert.deepEqual(mine.asked("talks.open")[0]?.args, {});
  await eventually(() => mine.asked("ui.open").length === 1, "the view is shown");
  const view = await mine.open("view.html", { near: DOC });
  await changed(mine, view, "talks.list", { items: [], next: null });
  assert.equal(await view.getByRole("button", { name: "Talk about this document" }).count(), 0);
  await press(view, "Start a conversation");
  await eventually(() => mine.asked("talks.open").length === 2, "it still talks");
});

test("a person who says no is shown no view", async (t) => {
  const declined = { answer: "declined", talk: null } as const;
  const mine = await tisty(t, { answers: { ...answers, "talks.open": declined } });
  assert.ok(await mine.command("talk", { doc: DOC }));
  assert.equal(mine.asked("ui.open").length, 0);
});

test("talks.open denied from the menu: the command fails, so Tisty says why", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "talks.open": refuses("denied") } });
  assert.equal(await mine.command("talk", { doc: DOC }), false);
  assert.equal(mine.asked("ui.open").length, 0);
});

test("without ui.open the conversation opens all the same, and waits in the view", async (t) => {
  const mine = await tisty(t, { without: ["ui.open"], answers });
  assert.ok(await mine.command("talk", { doc: DOC }));
  await eventually(() => mine.asked("ui.open")[0]?.refused === "denied", "Tisty says no");
  assert.equal(mine.asked("talks.open")[0]?.refused, null);
});

test("beside something with a conversation under way, the view goes straight to it", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await mine.open("view.html", { near: DOC });
  await changed(mine, view, "talks.list", { items: [card({ of: { doc: DOC } })], next: null });
  await changed(mine, view, "talks.get", reading([said("1", "Hello")]));
  await view.getByRole("heading", { name: "Plan the trip" }).waitFor();
  await view.getByText("Hello").waitFor();
  assert.equal(mine.asked("talks.open").length, 0);
  await press(view, "All conversations");
  await changed(mine, view, "talks.list", { items: [card({ of: { doc: DOC } })], next: null });
  await view.getByRole("button", { name: "Plan the trip" }).waitFor();
});

for (const [near, name, of] of [
  [DOC, "Talk about this document", { doc: DOC }],
  [TASK, "Talk about this task", { task: TASK }],
] as const) {
  test(`beside one with none, the view offers to ${name.toLowerCase()}`, async (t) => {
    const mine = await tisty(t, { answers });
    const view = await mine.open("view.html", { near });
    await changed(mine, view, "talks.list", { items: [card()], next: null });
    await press(view, name);
    await eventually(() => mine.asked("talks.open").length === 1, "it is opened");
    assert.deepEqual(mine.asked("talks.open")[0]?.args, { of });
    await changed(mine, view, "talks.get", reading([], { talk: TALK }));
  });
}
