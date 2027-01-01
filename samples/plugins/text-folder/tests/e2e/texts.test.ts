import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { answers, card, listed, press } from "../texts.ts";

test("a person chooses a folder, sees its texts come and stops it", async (t) => {
  const mine = await tisty(t, { answers, language: "es" });
  const view = await mine.open("view.html");
  await press(view, "Elegir la carpeta");
  await mine.change(view, "mirror.list", listed(card(null, { said: "Aún no llega nada" })));
  await view.getByRole("status").getByText("Aún no llega nada").waitFor();
  await mine.change(view, "mirror.list", listed(card("a.md"), card("b.md")));
  await view.getByRole("status").getByText("Llegaron 2 documentos.").waitFor();

  await press(view, "Detener");
  await eventually(() => mine.asked("mirror.drop").length === 1, "it stops");
  assert.deepEqual(mine.asked("mirror.drop")[0]?.args, { mirror: "texts" });
  await mine.change(view, "mirror.list", listed());
  await view.getByRole("button", { name: "Elegir la carpeta" }).waitFor();
});
