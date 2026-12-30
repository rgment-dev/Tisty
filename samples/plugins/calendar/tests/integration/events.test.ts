import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { answers, dayIn, MIDDLE, showing, task } from "../month.ts";

const DENIED = "What Tisty says of denied";

test("places.ask and files.read answered: every event of the file shows on its day", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, [task()]);
  await view.getByRole("button", { name: "Show a calendar file" }).click();
  await dayIn(view, MIDDLE).getByText("18:30 Event b").waitFor();
  await dayIn(view, MIDDLE).getByText("Event a").waitFor();
  const asked = { kind: "files", uses: ["read"], once: true, endings: ["ics"] };
  assert.deepEqual(mine.asked("places.ask")[0]?.args, asked);
});

test("a person who chooses no file loses nothing", async (t) => {
  const none = { answer: "declined", items: [] } as const;
  const mine = await tisty(t, { answers: { ...answers, "places.ask": none } });
  const view = await showing(mine, [task()]);
  await view.getByRole("button", { name: "Show a calendar file" }).click();
  await eventually(() => mine.asked("places.ask").length === 1, "it is asked for");
  assert.equal(await view.getByRole("alert").count(), 0);
  assert.equal(mine.asked("files.read").length, 0);
});

test("without files.pick no file is asked for, and it says why", async (t) => {
  const mine = await tisty(t, { without: ["files.pick"], answers });
  const view = await showing(mine, [task()]);
  await view.getByRole("button", { name: "Show a calendar file" }).click();
  await view.getByRole("alert").getByText(DENIED).waitFor();
  assert.equal(mine.asked("places.ask")[0]?.refused, "denied");
});

test("files.read denied: it says why, and the tasks stay", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "files.read": refuses("denied") } });
  const view = await showing(mine, [task()]);
  await view.getByRole("button", { name: "Show a calendar file" }).click();
  await view.getByRole("alert").getByText(DENIED).waitFor();
  await dayIn(view, MIDDLE).getByText("Paint").waitFor();
});
