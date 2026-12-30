import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { answers, columnIn, showing, task, told } from "../board.ts";

test("a person completes a task by dragging it to the last column", async (t) => {
  const mine = await tisty(t, { answers, language: "es" });
  const view = await showing(mine, task({ title: "Pintar la cerca" }));
  await view.getByRole("heading", { name: "Home (1)" }).waitFor();
  await view.getByRole("button").dragTo(columnIn(view, "Hechas hoy"));
  await eventually(() => mine.asked("tasks.close").length === 1, "it is completed");
  assert.deepEqual(mine.asked("tasks.close")[0]?.args, { id: task().id, reopen: false });

  await told(mine, view, "closed", [task({ title: "Pintar la cerca", closed: true })]);
  await told(mine, view, "open", []);
  await view.getByRole("heading", { name: "Hechas hoy (1)" }).waitFor();
  await view.getByRole("heading", { name: "Home (0)" }).waitFor();
});
