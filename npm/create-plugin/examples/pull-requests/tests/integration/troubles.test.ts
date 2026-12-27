import assert from "node:assert/strict";
import { test } from "node:test";
import { refuses, tisty } from "../../sdk/simulated.mjs";
import { failing, pull, SETTINGS, says } from "../github.ts";
import { looked, marks } from "../looks.ts";

test("a token Tisty cannot send says to look at the settings", async (t) => {
  const mine = await tisty(t, { answers: { "settings.get": SETTINGS } });
  await mine.open("index.html");
  await looked(mine, 1);
  assert.equal(mine.asked("network.fetch")[0]?.refused, "unfit");
  const view = await mine.open("view.html");
  await view.getByRole("alert").getByText("Add the repository").waitFor();
});

test("with no connection it says so, and waits before asking again", async (t) => {
  const mine = await tisty(t, {
    answers: { "settings.get": SETTINGS, "network.fetch": refuses("failed") },
  });
  const index = await mine.open("index.html");
  await looked(mine, 1);
  const view = await mine.open("view.html");
  await view.getByRole("alert").getByText("GitHub could not be reached.").waitFor();

  await index.page().close();
  await mine.open("index.html");
  await looked(mine, 2);
  assert.equal(mine.asked("network.fetch").length, 1);
});

test("a refused token is not tried again until the settings change", async (t) => {
  const mine = await tisty(t, {
    answers: { "settings.get": SETTINGS, "network.fetch": failing(401) },
  });
  const first = await mine.open("index.html");
  await looked(mine, 1);
  const view = await mine.open("view.html");
  await view.getByRole("alert").getByText("GitHub did not accept the token.").waitFor();

  await first.page().close();
  const index = await mine.open("index.html");
  await looked(mine, 2);
  assert.equal(mine.asked("network.fetch").length, 1);

  await mine.ask(index, "settings.changed", {});
  await looked(mine, 3);
  assert.equal(mine.asked("network.fetch").length, 2);
});

test("while GitHub asks to wait, not even Check now asks it", async (t) => {
  const mine = await tisty(t, {
    answers: {
      "settings.get": SETTINGS,
      "network.fetch": failing(429, "", { "retry-after": "600" }),
    },
  });
  await mine.open("index.html");
  await looked(mine, 1);
  const view = await mine.open("view.html");
  await view.getByRole("button", { name: "Check now" }).click();
  await looked(mine, 2);
  await view.getByRole("alert").getByText("GitHub asked to wait.").waitFor();
  assert.equal(mine.asked("network.fetch").length, 1);
});

test("the sidebar is marked while something is wrong, and not once it is mended", async (t) => {
  let isAccepted = false;
  const mine = await tisty(t, {
    answers: {
      "settings.get": SETTINGS,
      "network.fetch": () => (isAccepted ? says([pull(1, "Fix the gate")]) : failing(401)),
    },
  });
  const index = await mine.open("index.html");
  await looked(mine, 1);
  isAccepted = true;
  await mine.ask(index, "settings.changed", {});
  await looked(mine, 2);
  assert.deepEqual(marks(mine), [1, 0]);
  assert.deepEqual(mine.asked("ui.setItems")[0]?.args, {
    items: [{ kind: "view", id: "status", count: 1 }],
  });
});

test("what GitHub says of a refused token goes nowhere", async (t) => {
  const marker = "the-token-itself";
  const mine = await tisty(t, {
    answers: { "settings.get": SETTINGS, "network.fetch": failing(401, marker) },
  });
  await mine.open("index.html");
  await looked(mine, 1);
  const view = await mine.open("view.html");
  await view.getByRole("alert").waitFor();
  assert.doesNotMatch(JSON.stringify(mine.calls.map(({ args }) => args)), new RegExp(marker));
  assert.doesNotMatch((await view.locator("body").textContent()) ?? "", new RegExp(marker));
});
