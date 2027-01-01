import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { answers, card, mirroring, press, target } from "../mirror.ts";

test("a person chooses where, starts the mirror, follows it and stops it", async (t) => {
  const mine = await tisty(t, { answers, language: "es" });
  const view = await mirroring(mine, [], []);
  await view.getByText("Elige la carpeta de este equipo.").waitFor();
  await press(view, "Elegir la carpeta del equipo");
  await eventually(() => mine.asked("places.ask").length === 1, "it is asked for");
  await mine.change(view, "places.list", { items: [target({ title: "Notas" })], next: null });
  await view.getByText("Los archivos están en «Notas».").waitFor();
  await press(view, "Empezar");
  await eventually(() => mine.asked("mirror.set").length === 1, "it starts");

  await mine.change(view, "mirror.list", {
    items: [card({ said: "Al día" }, "Viaje.md")],
    next: null,
  });
  await view.getByRole("listitem").getByText("Viaje.md").waitFor();
  await view.getByText("Al día", { exact: true }).waitFor();
  assert.equal(await view.getByRole("button", { name: "Empezar" }).count(), 0);

  await press(view, "Detener");
  await eventually(() => mine.asked("mirror.drop").length === 1, "it stops");
  await mine.change(view, "mirror.list", { items: [], next: null });
  await view.getByRole("button", { name: "Empezar" }).waitFor();
});
