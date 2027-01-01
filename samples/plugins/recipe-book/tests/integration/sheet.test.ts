import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import {
  answers,
  cooking,
  DOC,
  draft,
  HEADER,
  press,
  recipe,
  SOUP,
  sentBy,
  settled,
  VERSION,
} from "../recipes.ts";

const DENIED = "What Tisty says of denied";
const of = { doc: DOC };

test("what is written is held with its header, saved, and its header never shows", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await cooking(mine);
  const field = view.getByRole("textbox", { name: "Recipe" });
  assert.equal(await field.inputValue(), SOUP);
  await field.fill("# Soup\n\n- Water");
  await press(view, "Save");
  await eventually(() => mine.asked("drafts.save").length === 1, "it is saved");
  assert.deepEqual(mine.asked("drafts.hold")[0]?.args, {
    to: { of },
    text: `${HEADER}# Soup\n\n- Water`,
    print: "p1",
  });
  assert.deepEqual(mine.asked("drafts.save")[0]?.args, { draft: "d1" });
  await view.getByRole("button", { name: "Save", exact: true }).waitFor({ state: "detached" });
  assert.equal(await field.inputValue(), "# Soup\n\n- Water");
});

test("what somebody else writes shows, but never over what the person is writing", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await cooking(mine);
  const field = view.getByRole("textbox", { name: "Recipe" });
  await mine.change(view, "docs.get", recipe("# Broth", "p2"));
  assert.equal(await field.inputValue(), "# Broth");
  await field.fill("# Mine");
  await mine.change(view, "docs.get", recipe("# Theirs", "p3"));
  assert.equal(await field.inputValue(), "# Mine");
  await field.fill("# Mine!");
  await eventually(() => mine.asked("drafts.hold").length === 2, "it is held again");
  assert.deepEqual(mine.asked("drafts.hold")[1]?.args, {
    to: { of },
    text: `${HEADER}# Mine!`,
    draft: "d1",
    print: "p2",
  });
  await press(view, "Discard changes");
  await eventually(() => mine.asked("drafts.drop").length === 1, "it is let go");
  await view.getByRole("button", { name: "Save", exact: true }).waitFor({ state: "detached" });
  assert.equal(await field.inputValue(), "# Theirs");
});

test("what was left without saving comes back", async (t) => {
  const left = { items: [draft(`${HEADER}# Left`)], next: null };
  const mine = await tisty(t, { answers: { ...answers, "drafts.get": left } });
  const view = await cooking(mine);
  await view.getByRole("button", { name: "Save", exact: true }).waitFor();
  assert.equal(await view.getByRole("textbox", { name: "Recipe" }).inputValue(), "# Left");
});

test("a save that clashes shows both, and the person keeps theirs or lets go of it", async (t) => {
  let answer: "done" | "waiting" = "waiting";
  const save = () => ({ ...settled, answer });
  const mine = await tisty(t, { answers: { ...answers, "drafts.save": save } });
  const view = await cooking(mine);
  const field = view.getByRole("textbox", { name: "Recipe" });
  await field.fill("# Mine");
  await mine.change(view, "docs.get", recipe("# Theirs", "p3"));
  await press(view, "Save");
  await view.getByRole("status").getByText("Somebody else changed the same part").waitFor();
  await view.getByText("# Theirs").waitFor();
  assert.equal(await field.inputValue(), "# Mine");
  answer = "done";
  await press(view, "Keep mine");
  await eventually(() => mine.asked("drafts.save").length === 2, "it is saved");
  assert.equal(mine.asked("drafts.drop").length, 1);
  assert.deepEqual(mine.asked("drafts.hold").at(-1)?.args, {
    to: { of },
    text: `${HEADER}# Mine`,
    print: "p3",
  });
  await view.getByRole("button", { name: "Keep mine" }).waitFor({ state: "detached" });
  assert.equal(await field.inputValue(), "# Mine");
});

for (const method of ["drafts.save", "drafts.drop"] as const) {
  test(`${method} denied: it says why, and what was written stays`, async (t) => {
    const mine = await tisty(t, { answers: { ...answers, [method]: refuses("denied") } });
    const view = await cooking(mine);
    const field = view.getByRole("textbox", { name: "Recipe" });
    await field.fill("# Mine");
    await press(view, method === "drafts.save" ? "Save" : "Discard changes");
    await view.getByRole("alert").getByText(DENIED).waitFor();
    assert.equal(await field.inputValue(), "# Mine");
    await view.getByRole("button", { name: "Save", exact: true }).waitFor();
  });
}

test("without docs.write what is written is not held, and it says so at once", async (t) => {
  const mine = await tisty(t, { without: ["docs.write"], answers });
  const view = await cooking(mine);
  assert.equal(await view.getByRole("alert").count(), 0);
  await view.getByRole("textbox", { name: "Recipe" }).fill("# Mine");
  await eventually(() => mine.asked("drafts.hold")[0]?.refused === "denied", "Tisty says no");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  assert.equal(mine.asked("drafts.get")[0]?.refused, "denied");
});

test("a photo is kept in Tisty and goes at the end of the recipe", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await cooking(mine);
  await press(view, "Add a photo");
  await eventually(() => mine.asked("drafts.hold").length === 1, "it is held");
  const { text = "" } = sentBy(mine, "drafts.hold");
  assert.ok(text.endsWith("- Salt\n\n![](soup.png)\n"), text);
});

test("a photo not chosen changes nothing, and without files.add it says why", async (t) => {
  const none = { answer: "declined", items: [] } as const;
  const mine = await tisty(t, { answers: { ...answers, "places.ask": none } });
  await press(await cooking(mine), "Add a photo");
  await eventually(() => mine.asked("places.ask").length === 1, "it is asked for");
  assert.equal(mine.asked("files.add").length, 0);
  const shut = await tisty(t, { without: ["files.add"], answers });
  const view = await cooking(shut);
  await press(view, "Add a photo");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  assert.equal(shut.asked("drafts.hold").length, 0);
});

test("the day it was cooked goes in its header, and shows", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await cooking(mine);
  await view.getByText("Last cooked: 2026-01-02").waitFor();
  await press(view, "I cooked it today");
  await eventually(() => mine.asked("docs.setFields").length === 1, "it is noted");
  assert.deepEqual(mine.asked("docs.setFields")[0]?.args, {
    items: [{ id: DOC, fields: { cooked: "2026-01-01" } }],
  });
});

test("the ingredients are added to the tasks as the steps of one, and once if pressed twice", async (t) => {
  let release = () => {};
  const written = new Promise<void>((done) => {
    release = done;
  });
  const slow = () => written.then(() => ({ id: "t1", created: true }));
  const mine = await tisty(t, { answers: { ...answers, "tasks.create": slow } });
  const view = await cooking(mine);
  const button = view.getByRole("button", { name: "Add them to my tasks" });
  await button.dblclick();
  assert.ok(await button.isDisabled());
  release();
  await view.getByRole("status").getByText("Added to your tasks.").waitFor();
  assert.deepEqual(
    mine.asked("tasks.create").map(({ args }) => args),
    [{ title: "Buy for “Soup”", steps: ["Water", "Salt"] }],
  );
});

for (const [permission, name] of [
  ["docs.organize", "I cooked it today"],
  ["tasks.write", "Add them to my tasks"],
  ["history.keep", "Keep this version"],
  ["history.restore", "Go back to it"],
] as const) {
  test(`without ${permission} only "${name}" says why it cannot`, async (t) => {
    const mine = await tisty(t, { without: [permission], answers });
    const view = await cooking(mine);
    await press(view, name);
    await view.getByRole("alert").getByText(DENIED).waitFor();
    assert.equal(await view.getByRole("textbox", { name: "Recipe" }).inputValue(), SOUP);
  });
}

test("a version is kept, and going back to one is proposed to the person", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await cooking(mine);
  await view.getByText("Before the salt").waitFor();
  await press(view, "Keep this version");
  await eventually(() => mine.asked("history.list").length === 2, "they are read again");
  assert.deepEqual(mine.asked("history.keep")[0]?.args, { of });
  await press(view, "Go back to it");
  await eventually(() => mine.asked("history.restore").length === 1, "it is proposed");
  assert.deepEqual(mine.asked("history.restore")[0]?.args, { of: VERSION.of });
});

test("keeping a version saves first what is not saved, and keeps none if it clashes", async (t) => {
  for (const [answer, kept] of [
    ["done", 1],
    ["waiting", 0],
  ] as const) {
    const save = { ...settled, answer };
    const mine = await tisty(t, { answers: { ...answers, "drafts.save": save } });
    const view = await cooking(mine);
    await view.getByRole("textbox", { name: "Recipe" }).fill("# Mine");
    await press(view, "Keep this version");
    await eventually(() => mine.asked("history.list").length === 2 + kept, "it ends");
    assert.equal(mine.asked("drafts.save").length, 1);
    assert.equal(mine.asked("history.keep").length, kept);
  }
});

test("without history.read the recipe shows with no versions", async (t) => {
  const mine = await tisty(t, { without: ["history.read"], answers });
  const view = await cooking(mine);
  await view.getByText("Last cooked: 2026-01-02").waitFor();
  assert.equal(mine.asked("history.list")[0]?.refused, "denied");
  assert.equal(await view.getByRole("alert").count(), 0);
  assert.equal(await view.getByRole("heading", { name: "Versions" }).count(), 0);
});

test("one that turns read only can no longer be written", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await cooking(mine);
  const sheet = { doc: DOC, title: "Soup", pageOfTitle: null, today: "2026-01-01" };
  await mine.ask(view, "sheet.changed", { ...sheet, writable: false });
  assert.equal(await view.getByRole("textbox", { name: "Recipe" }).isEditable(), false);
  assert.ok(await view.getByRole("button", { name: "Add a photo" }).isDisabled());
});

test("what is typed while Tisty holds a change goes in one call more", async (t) => {
  let release = () => {};
  const first = new Promise<void>((done) => {
    release = done;
  });
  const slow = {
    ...answers,
    "drafts.hold": async ({ text }: { text: string }) => {
      await first;
      return draft(text);
    },
  };
  const mine = await tisty(t, { answers: slow });
  const view = await cooking(mine);
  const field = view.getByRole("textbox", { name: "Recipe" });
  for (const text of ["a", "ab", "abc", "abcd"]) await field.fill(text);
  release();
  await press(view, "Save");
  await eventually(() => mine.asked("drafts.save").length === 1, "it is saved");
  const sent = mine.asked("drafts.hold").map(({ args }) => (args as { text: string }).text);
  assert.deepEqual([sent.length, sent.at(-1)], [2, `${HEADER}abcd`]);
});

test("docs.get denied: it says why instead of an empty page", async (t) => {
  const mine = await tisty(t, { without: ["docs.read"], answers });
  const view = await mine.open("sheet.html", { sheet: { doc: DOC, writable: true } });
  await view.getByRole("alert").getByText(DENIED).waitFor();
});
