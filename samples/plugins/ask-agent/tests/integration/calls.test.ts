import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { answers, asking, press, reading, said, sent, TALK } from "../talk.ts";

const ANSWERED = reading([sent("1", "Why are there tides?"), said("2", "The moon.")]);

test("talks.open answered: it names no agent, and the question goes to the field of Tisty", async (t) => {
  const mine = await tisty(t, { answers });
  await asking(mine);
  assert.deepEqual(mine.asked("talks.open")[0]?.args, {});
  assert.deepEqual(mine.asked("talks.fill")[0]?.args, {
    talk: TALK,
    text: "Why are there tides?",
  });
});

test("talks.open declined: nothing is asked, and nothing went wrong", async (t) => {
  const declined = { answer: "declined", talk: null } as const;
  const mine = await tisty(t, { answers: { ...answers, "talks.open": declined } });
  const view = await mine.open("view.html");
  await view.getByRole("textbox").fill("Why?");
  await press(view, "Ask");
  await eventually(() => mine.asked("talks.open").length === 1, "it is asked for");
  await eventually(() => view.getByRole("button", { name: "Ask" }).isEnabled(), "it may ask again");
  assert.equal(mine.asked("talks.fill").length, 0);
  assert.equal(await view.getByRole("alert").count(), 0);
});

test("talks.open denied: it says why, and the question stays written", async (t) => {
  const mine = await tisty(t, { without: ["talks.open"], answers });
  const view = await mine.open("view.html");
  await view.getByRole("textbox").fill("Why?");
  await press(view, "Ask");
  await view.getByRole("alert").getByText("What Tisty says of denied").waitFor();
  assert.equal(await view.getByRole("textbox").inputValue(), "Why?");
});

for (const method of ["talks.fill", "talks.get"] as const) {
  test(`${method} denied: it says why`, async (t) => {
    const mine = await tisty(t, { answers: { ...answers, [method]: refuses("denied") } });
    const view = await mine.open("view.html");
    await view.getByRole("textbox").fill("Why?");
    await press(view, "Ask");
    await view.getByRole("alert").getByText("What Tisty says of denied").waitFor();
  });
}

test("a second question goes on with the same conversation, and one that ended opens another", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await asking(mine);
  await press(view, "Ask");
  await eventually(() => mine.asked("talks.fill").length === 2, "the second is in the field");
  assert.equal(mine.asked("talks.open").length, 1);
  await mine.change(view, "talks.get", null, { kind: "over" });
  await view.getByText("The conversation ended.").waitFor();
  await press(view, "Ask");
  await eventually(() => mine.asked("talks.fill").length === 3, "the third is in the field");
  assert.equal(mine.asked("talks.open").length, 2);
  assert.equal(mine.asked("live.drop").length, 1);
});

test("an agent that stops before it answers says so, and there is nothing to keep", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await asking(mine);
  const told = { kind: "notice", id: "2", text: "The agent stopped." } as const;
  await mine.change(view, "talks.get", reading([sent("1", "Why?"), told]));
  await view.getByText("The agent stopped.").waitFor();
  assert.equal(await view.getByRole("button", { name: "Keep as a document" }).count(), 0);
});

test("texts.draw denied: it says why, and the answer can still be kept", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "texts.draw": refuses("invalid") } });
  const view = await asking(mine);
  await mine.change(view, "talks.get", ANSWERED);
  await view.getByRole("alert").getByText("What Tisty says of invalid").waitFor();
  await press(view, "Keep as a document");
  await eventually(() => mine.asked("docs.create").length === 1, "it is kept");
});

test("texts.draw answered: what is said while it draws goes in one drawing more", async (t) => {
  const waiting: (() => void)[] = [];
  const slow = ({ text }: { text: string }) =>
    new Promise<{ html: string }>((done) => waiting.push(() => done({ html: `<p>${text}</p>` })));
  const mine = await tisty(t, { answers: { ...answers, "texts.draw": slow } });
  const view = await asking(mine);
  for (const text of ["The", "The moon", "The moon."])
    await mine.change(view, "talks.get", reading([sent("1", "Why?"), said("2", text)]));
  for (const _ of [1, 2]) {
    await eventually(() => waiting.length === 1, "Tisty is asked to draw");
    waiting.shift()?.();
  }
  await view.getByText("The moon.", { exact: true }).waitFor();
  const drawn = mine.asked("texts.draw").map(({ args }) => (args as { text: string }).text);
  assert.deepEqual(drawn, ["The", "The moon."]);
});

test("texts.openLink answered: a link is opened by its number, with the text it came from", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await asking(mine);
  await mine.change(view, "talks.get", ANSWERED);
  await view.getByRole("link", { name: "more" }).click();
  await eventually(() => mine.asked("texts.openLink").length === 1, "it is opened");
  assert.deepEqual(mine.asked("texts.openLink")[0]?.args, { text: "The moon.", link: 4 });
});

for (const [permission, method] of [
  ["ui.open", "texts.openLink"],
  ["docs.add", "docs.create"],
] as const) {
  test(`${method} denied: without ${permission} it says why, and the answer still shows`, async (t) => {
    const mine = await tisty(t, { without: [permission], answers });
    const view = await asking(mine);
    await mine.change(view, "talks.get", ANSWERED);
    if (method === "docs.create") await press(view, "Keep as a document");
    else await view.getByRole("link", { name: "more" }).click();
    await view.getByRole("alert").getByText("What Tisty says of denied").waitFor();
    await view.getByText("The moon.").waitFor();
  });
}

test("docs.create answered: an answer is kept once, and only when it is whole", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await asking(mine);
  await mine.change(view, "talks.get", { ...ANSWERED, state: "working" });
  await view.getByText("The moon.").waitFor();
  assert.equal(await view.getByRole("button", { name: "Keep as a document" }).count(), 0);
  await mine.change(view, "talks.get", ANSWERED);
  await press(view, "Keep as a document");
  await view.getByText("The answer is a document now.").waitFor();
  assert.deepEqual(mine.asked("docs.create")[0]?.args, {
    text: "# Why are there tides?\n\nThe moon.\n",
  });
  assert.equal(await view.getByRole("button", { name: "Keep as a document" }).count(), 0);
});

test("talks.close answered: the conversation ends, and what was said stays", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await asking(mine);
  await mine.change(view, "talks.get", ANSWERED);
  await press(view, "End the conversation");
  await eventually(() => mine.asked("talks.close").length === 1, "it is ended");
  assert.deepEqual(mine.asked("talks.close")[0]?.args, { talk: TALK });
  await view.getByText("The moon.").waitFor();
});

test("talks.close denied: it says why, and the conversation goes on", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "talks.close": refuses("denied") } });
  const view = await asking(mine);
  await press(view, "End the conversation");
  await view.getByRole("alert").getByText("What Tisty says of denied").waitFor();
  await view.getByRole("button", { name: "End the conversation" }).waitFor();
});
