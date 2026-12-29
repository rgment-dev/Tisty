import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { answers, card, cooking, DOC, HEADER, press, recipe, told } from "../recipes.ts";

test("a person makes a recipe, writes it, saves it and buys what it takes", async (t) => {
  const mine = await tisty(t, { answers, language: "es" });
  const view = await mine.open("view.html");
  await told(mine, view, "docs.list", { items: [], next: null });
  await press(view, "Nueva receta");
  await eventually(() => mine.asked("ui.open").length === 1, "it opens");
  await told(mine, view, "docs.list", { items: [card({ title: "Nueva receta" })], next: null });
  await view.getByRole("listitem").getByText("Nueva receta").waitFor();

  const other = await tisty(t, { answers, language: "es" });
  const sheet = await cooking(other, recipe("# Nueva receta\n"));
  await sheet.getByRole("textbox", { name: "Receta" }).fill("# Sopa\n\n- Agua\n- Sal\n- Papas\n");
  await sheet.getByRole("listitem").getByText("Papas").waitFor();
  await press(sheet, "Guardar");
  await eventually(() => other.asked("drafts.save").length === 1, "it is saved");
  assert.deepEqual(other.asked("drafts.hold").at(-1)?.args, {
    to: { of: { doc: DOC } },
    text: `${HEADER}# Sopa\n\n- Agua\n- Sal\n- Papas\n`,
    print: "p1",
  });
  await press(sheet, "Agregarlos a mis tareas");
  await sheet.getByRole("status").getByText("Se agregaron 3 tareas.").waitFor();
});
