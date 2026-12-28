import assert from "node:assert/strict";
import { test } from "node:test";
import { refuses, tisty } from "../../sdk/simulated.mjs";
import { pull, SETTINGS, says } from "../github.ts";
import { looked, marks } from "../looks.ts";

const PULLS = [pull(7, "Paint the fence"), pull(3, "Fix the gate")];
const answers = { "settings.get": SETTINGS, "network.fetch": says(PULLS) };

test("a check adds one task for each pull request, the oldest first", async (t) => {
  const mine = await tisty(t, { answers });
  await mine.open("index.html");
  await looked(mine, 1);
  assert.deepEqual(
    mine.asked("tasks.create").map(({ args }) => args),
    [
      { title: "Fix the gate (#3)", source: PULLS[1]?.url, list: "list-1" },
      { title: "Paint the fence (#7)", source: PULLS[0]?.url, list: "list-1" },
    ],
  );
  assert.deepEqual(marks(mine), [0]);
});

test("without a chosen list, a task goes in none", async (t) => {
  const mine = await tisty(t, {
    answers: { ...answers, "settings.get": { ...SETTINGS, list: null } },
  });
  await mine.open("index.html");
  await looked(mine, 1);
  assert.deepEqual(mine.asked("tasks.create")[0]?.args, {
    title: "Fix the gate (#3)",
    source: PULLS[1]?.url,
  });
});

test("GitHub is asked with the token Tisty adds, and with what the person wrote as variables", async (t) => {
  const mine = await tisty(t, { answers });
  await mine.open("index.html");
  await looked(mine, 1);
  const asked = mine.asked("network.fetch")[0];
  assert.ok(asked);
  const { body, ...request } = asked.args as { body: string };
  assert.deepEqual(request, {
    url: "https://api.github.com/graphql",
    method: "POST",
    headers: { "content-type": "application/json" },
    secret: { as: "bearer", setting: "token" },
  });
  const { query, variables } = JSON.parse(body);
  assert.deepEqual(variables, { owner: "ana", name: "garden", label: "review" });
  assert.doesNotMatch(query, /ana|garden|"review"/);
});

test("with settings missing, GitHub is not asked at all", async (t) => {
  const mine = await tisty(t);
  await mine.open("index.html");
  await looked(mine, 1);
  assert.equal(mine.asked("network.fetch").length, 0);
  const view = await mine.open("view.html");
  await view.getByRole("alert").getByText("Add the repository").waitFor();
});

test("when Tisty takes no more tasks for now, the rest wait a minute and nothing is wrong", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "tasks.create": refuses("busy") } });
  await mine.open("index.html");
  await looked(mine, 1);
  const kept = mine.asked("store.set").at(-1)?.args as {
    value: { at: number; next: number; trouble: string | null };
  };
  assert.equal(kept.value.next - kept.value.at, 60_000);
  assert.equal(kept.value.trouble, null);
  assert.equal(mine.asked("tasks.create").length, 1);
  assert.deepEqual(marks(mine), [0]);
  const view = await mine.open("view.html");
  await view.getByText("2 open pull requests have the label.").waitFor();
  assert.equal(await view.getByRole("alert").count(), 0);
});
