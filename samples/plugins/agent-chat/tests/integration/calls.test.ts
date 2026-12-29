import assert from "node:assert/strict";
import { test } from "node:test";
import type { LiveWatchArgs } from "tisty-api";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { answers, card, changed, OTHER, press, reading, said, TALK, talking } from "../talk.ts";

const MODEL = {
  option: "model",
  title: "Model",
  value: "small",
  values: [
    { value: "small", title: "Small" },
    { value: "large", title: "Large" },
  ],
};
const WORKING = reading([said("1", "Hello")], { state: "working", options: [MODEL] });

for (const [name, method, args] of [
  ["Quote", "talks.fill", { talk: TALK, text: "> Hello\n\n" }],
  ["Stop", "talks.stop", { talk: TALK }],
  ["Go on in the terminal", "talks.handOff", { talk: TALK }],
  ["Close the conversation", "talks.close", { talk: TALK }],
] as const) {
  test(`${method} answered: ${name} asks Tisty for it`, async (t) => {
    const mine = await tisty(t, { answers });
    const view = await talking(mine, WORKING);
    await press(view, name);
    await eventually(() => mine.asked(method).length === 1, `${method} is asked`);
    assert.deepEqual(mine.asked(method)[0]?.args, args);
  });

  test(`${method} denied: it says why, and the conversation stays`, async (t) => {
    const mine = await tisty(t, { answers: { ...answers, [method]: refuses("denied") } });
    const view = await talking(mine, WORKING);
    await press(view, name);
    await view.getByRole("alert").getByText("What Tisty says of denied").waitFor();
    await view.getByText("Hello").waitFor();
  });
}

test("talks.set answered: the choice shows only once Tisty says it changed", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await talking(mine, WORKING);
  const list = view.getByRole("combobox", { name: "Model" });
  await list.selectOption("large");
  await eventually(() => mine.asked("talks.set").length === 1, "the change is proposed");
  assert.deepEqual(mine.asked("talks.set")[0]?.args, {
    talk: TALK,
    option: "model",
    value: "large",
  });
  assert.equal(await list.inputValue(), "small");
  const options = [{ ...MODEL, value: "large" }];
  await changed(mine, view, "talks.get", reading([], { options }), "more");
  assert.equal(await list.inputValue(), "large");
});

test("talks.set denied: it says why", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "talks.set": refuses("denied") } });
  const view = await talking(mine, WORKING);
  await view.getByRole("combobox", { name: "Model" }).selectOption("large");
  await view.getByRole("alert").waitFor();
});

test("talks.open answered: a conversation the person refuses opens nothing", async (t) => {
  const declined = { answer: "declined", talk: null } as const;
  const mine = await tisty(t, { answers: { ...answers, "talks.open": declined } });
  const view = await mine.open("view.html");
  await changed(mine, view, "talks.list", { items: [], next: null });
  await press(view, "Start a conversation");
  await eventually(() => mine.asked("talks.open").length === 1, "it is asked for");
  await view.getByText("You have no conversations yet.").waitFor();
  assert.equal(await view.getByRole("alert").count(), 0);
});

test("talks.open denied: it says why, and the list stays", async (t) => {
  const mine = await tisty(t, { without: ["talks.open"], answers });
  const view = await mine.open("view.html");
  await press(view, "Start a conversation");
  await view.getByRole("alert").getByText("What Tisty says of denied").waitFor();
  await view.getByRole("button", { name: "Start a conversation" }).waitFor();
});

test("live.watch refused: it says why instead of an empty list", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "live.watch": refuses("denied") } });
  const view = await mine.open("view.html");
  await view.getByRole("alert").getByText("What Tisty says of denied").waitFor();
  assert.equal(await view.getByText("You have no conversations yet.").count(), 0);
});

test("live.drop answered: going back stops watching the conversation", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await talking(mine, WORKING);
  await press(view, "All conversations");
  await eventually(() => mine.asked("live.drop").length === 1, "it is dropped");
  assert.deepEqual(mine.asked("live.drop")[0]?.args, { watch: "talks.get" });
  await view.getByRole("button", { name: "Plan the trip" }).waitFor();
});

test("a closed conversation is gone on with, and one that cannot be is not listed", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await mine.open("view.html");
  const closed = { state: "closed" } as const;
  const items = [card(closed), card({ ...closed, talk: OTHER, title: "Old", resumes: false })];
  await changed(mine, view, "talks.list", { items, next: null });
  assert.equal(await view.getByRole("button", { name: "Old" }).count(), 0);
  await press(view, "Plan the trip");
  await eventually(() => mine.asked("talks.open").length === 1, "it is opened again");
  assert.deepEqual(mine.asked("talks.open")[0]?.args, { resume: { talk: TALK } });
});

test("one opened twice before Tisty answers is watched once", async (t) => {
  let watched = 0;
  const watching = {
    ...answers,
    "live.watch": ({ method }: LiveWatchArgs) => {
      if (method === "talks.get") watched += 1;
      return { watch: method === "talks.get" ? `talk-${watched}` : method };
    },
  };
  const mine = await tisty(t, { answers: watching });
  const view = await mine.open("view.html");
  await changed(mine, view, "talks.list", { items: [card()], next: null });
  await view.getByRole("button", { name: "Plan the trip" }).evaluate((one) => {
    (one as HTMLElement).click();
    (one as HTMLElement).click();
  });
  await eventually(() => mine.asked("live.drop").length === 1, "the first is dropped");
  assert.deepEqual(mine.asked("live.drop")[0]?.args, { watch: "talk-1" });
});

test("more of an answer leaves open what the person opened, and the list as it was", async (t) => {
  const mine = await tisty(t, { answers });
  const thought = (text: string) => ({ kind: "thought", id: "1", text }) as const;
  const said = { state: "working", options: [MODEL] } as const;
  const view = await talking(mine, reading([thought("One")], said));
  await view.getByText("What it thought").click();
  const small = await view.locator("option").first().elementHandle();
  await changed(mine, view, "talks.get", reading([thought("One, two")], said), "more");
  assert.ok(await view.getByText("One, two").isVisible());
  assert.ok(await small?.evaluate((one) => one.isConnected));
});

test("a piece that comes again takes the place of the one before", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await talking(mine, reading([said("1", "Hel"), said("2", "Bye")]));
  await changed(mine, view, "talks.get", reading([said("1", "Hello"), said("3", "Again")]), "more");
  const texts = await view.locator(".piece").allInnerTexts();
  assert.deepEqual(
    texts.map((one) => one.split("\n")[0]),
    ["Hello", "Bye", "Again"],
  );
});

test("what Tisty tells before it names the watch is not lost", async (t) => {
  let tell = () => {};
  const told = new Promise<void>((done) => {
    tell = done;
  });
  const slow = {
    ...answers,
    "live.watch": async ({ method }: LiveWatchArgs) => {
      await told;
      return { watch: method };
    },
  };
  const mine = await tisty(t, { answers: slow });
  const view = await mine.open("view.html");
  await changed(mine, view, "talks.list", { items: [card()], next: null });
  tell();
  await view.getByRole("button", { name: "Plan the trip" }).waitFor();
});
