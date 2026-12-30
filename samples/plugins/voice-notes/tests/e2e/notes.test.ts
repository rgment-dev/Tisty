import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { KIND } from "../../src/core/days.ts";
import { answers, listed, noting, press, TODAY, told } from "../notes.ts";

test("a person adds a recording, writes about it and finds it under its day", async (t) => {
  const mine = await tisty(t, { answers, language: "es" });
  const view = await noting(mine);
  await view.getByText("Todavía no tienes notas.").waitFor();
  await press(view, "Agregar una grabación");
  const field = view.getByRole("textbox", { name: "¿De qué trata?" });
  await eventually(async () => (await field.inputValue()).includes("walk.mp3"), "it is added");
  await field.fill(`${await field.inputValue()}El paseo de hoy`);
  await press(view, "Guardar");
  await eventually(() => mine.asked("drafts.save").length === 1, "it is saved");
  assert.deepEqual(mine.asked("drafts.hold").at(-1)?.args, {
    to: { kind: KIND },
    text: "![](walk.mp3)\n\nEl paseo de hoy",
    draft: "d1",
  });
  await told(mine, view, listed([TODAY], "p2"));
  await view.getByRole("heading", { name: "miércoles, 7 de enero" }).waitFor();
  await view.getByText("Días con notas en la última semana: 2.").waitFor();
});
