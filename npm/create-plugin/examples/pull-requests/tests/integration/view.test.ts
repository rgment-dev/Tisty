import assert from "node:assert/strict";
import { test } from "node:test";
import type { Frame } from "playwright-core";
import type { Fetched } from "tisty-api";
import { lookIn, tisty } from "../../sdk/simulated.mjs";
import { failing, pull, SETTINGS, says } from "../github.ts";

const focused = (view: Frame) => view.evaluate(() => document.activeElement?.textContent);

test("before any check the view says so, and asks GitHub nothing", async (t) => {
  const mine = await tisty(t);
  const view = await mine.open("view.html");
  await view.getByText("GitHub has not been checked yet.").waitFor();
  assert.equal(mine.asked("network.fetch").length, 0);
});

test("Check now says it is checking, then what it found, and keeps the focus", async (t) => {
  const { promise, resolve: answer } = Promise.withResolvers<Fetched>();
  const mine = await tisty(t, {
    answers: { "settings.get": SETTINGS, "network.fetch": () => promise },
  });
  const view = await mine.open("view.html");
  await view.getByRole("button", { name: "Check now" }).press("Enter");
  await view.getByText("Checking GitHub…").waitFor();
  assert.equal(await focused(view), "Check now");

  answer(says([pull(1, "Fix the gate")]));
  await view.getByText("1 open pull request has the label.").waitFor();
  assert.equal(await focused(view), "Check now");
});

test("a trouble takes the place of what was found", async (t) => {
  const mine = await tisty(t, {
    answers: { "settings.get": SETTINGS, "network.fetch": failing(502) },
  });
  const view = await mine.open("view.html");
  await view.getByRole("button", { name: "Check now" }).click();
  await view.getByRole("alert").getByText("The check could not be completed.").waitFor();
  assert.equal(await view.getByText("the label.").count(), 0);
});

test("the words follow the language Tisty turns to", async (t) => {
  const mine = await tisty(t);
  const view = await mine.open("view.html");
  await view.getByText("GitHub has not been checked yet.").waitFor();
  await mine.ask(view, "look.changed", lookIn("fr"));
  await view.getByRole("button", { name: "Vérifier maintenant" }).waitFor();
});
