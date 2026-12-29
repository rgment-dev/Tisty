import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { nextMonth, plus } from "../../src/core/days.ts";
import { wordsIn } from "../../src/words/index.ts";
import { answers, dayIn, MIDDLE, showing, TODAY, task, told } from "../month.ts";

test("a person puts a task off for a day, finds it there, and looks at the next month", async (t) => {
  const mine = await tisty(t, { answers, language: "es" });
  const view = await showing(mine, [task({ title: "Pintar la cerca" })]);
  await view.getByRole("heading", { name: wordsIn("es").month(TODAY) }).waitFor();
  const names = await view.getByRole("columnheader").allInnerTexts();
  assert.deepEqual(names, ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"]);
  await view.getByRole("button", { name: "Pintar la cerca" }).dragTo(dayIn(view, plus(MIDDLE, 1)));
  await eventually(() => mine.asked("tasks.update").length === 1, "it is moved");
  await told(mine, view, [task({ title: "Pintar la cerca", day: plus(MIDDLE, 1) })]);
  await dayIn(view, plus(MIDDLE, 1)).getByText("Pintar la cerca").waitFor();

  await view.getByRole("button", { name: "Mes siguiente" }).click();
  await view.getByRole("heading", { name: wordsIn("es").month(nextMonth(TODAY)) }).waitFor();
  assert.equal(await view.getByText("Pintar la cerca").count(), 0);
  await view.getByRole("button", { name: "Mes anterior" }).click();
  await view.getByRole("button", { name: "Hoy", exact: true }).click();
  await view.getByText("Pintar la cerca").waitFor();
});
