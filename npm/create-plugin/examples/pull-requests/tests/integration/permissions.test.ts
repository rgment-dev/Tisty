import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { failing, pull, SETTINGS, says } from "../github.ts";
import { looked, marks } from "../looks.ts";

const answers = { "settings.get": SETTINGS, "network.fetch": says([pull(1, "Fix the gate")]) };
const DONE = { id: "task-1", created: true };
const DENIED = "What Tisty says of denied";

for (const [permission, method] of [
  ["network.fetch", "network.fetch"],
  ["settings.own", "settings.get"],
  ["tasks.write", "tasks.create"],
] as const) {
  test(`${method} denied: the view shows why, in Tisty's own words`, async (t) => {
    const mine = await tisty(t, { without: [permission], answers });
    await mine.open("index.html");
    await looked(mine, 1);
    assert.equal(mine.asked(method)[0]?.refused, "denied");
    const view = await mine.open("view.html");
    await view.getByRole("alert").getByText(DENIED).waitFor();
  });
}

test("a permission given back resumes the checks at once, as Tisty opens the page again", async (t) => {
  let isGiven = false;
  const mine = await tisty(t, {
    answers: { ...answers, "tasks.create": () => (isGiven ? DONE : refuses("denied")()) },
  });
  const index = await mine.open("index.html");
  await looked(mine, 1);
  await index.page().close();
  isGiven = true;
  await mine.open("index.html");
  await looked(mine, 2);
  assert.deepEqual(marks(mine), [1, 0]);
});

test("store.get and store.set denied: the page still remembers how long GitHub asked to wait", async (t) => {
  const mine = await tisty(t, {
    without: ["store.own"],
    answers: { ...answers, "network.fetch": failing(429, "", { "retry-after": "600" }) },
  });
  const view = await mine.open("view.html");
  const check = view.getByRole("button", { name: "Check now" });
  await check.click();
  await view.getByRole("alert").getByText("GitHub asked to wait.").waitFor();
  await check.click();
  await looked(mine, 2);
  assert.equal(mine.asked("network.fetch").length, 1);
  assert.equal(mine.asked("store.get")[0]?.refused, "denied");
  assert.equal(mine.asked("store.set")[0]?.refused, "denied");
});

test("ui.setItems denied: the tasks are added all the same", async (t) => {
  const mine = await tisty(t, { without: ["ui.views"], answers });
  await mine.open("index.html");
  await looked(mine, 1);
  assert.equal(mine.asked("ui.setItems")[0]?.refused, "denied");
  assert.equal(mine.asked("tasks.create").length, 1);
});

test("ui.open answered: Open settings asks Tisty for them", async (t) => {
  const mine = await tisty(t);
  const view = await mine.open("view.html");
  await view.getByRole("button", { name: "Open settings" }).click();
  await eventually(() => mine.asked("ui.open").length === 1, "the settings are asked for");
  assert.deepEqual(mine.asked("ui.open")[0]?.args, { kind: "settings" });
});

test("ui.open denied: the view stays as it was", async (t) => {
  const mine = await tisty(t, { without: ["ui.open"] });
  const view = await mine.open("view.html");
  await view.getByRole("button", { name: "Open settings" }).click();
  await eventually(() => mine.asked("ui.open")[0]?.refused === "denied", "Tisty says no");
  assert.equal(await view.getByRole("alert").count(), 0);
  await view.getByText("GitHub has not been checked yet.").waitFor();
});
