import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { answers, card, mirroring, press, target, told } from "../mirror.ts";

test("a person chooses where, starts the mirror, follows it and stops it", async (t) => {
  const mine = await tisty(t, { answers, language: "es" });
  const view = await mirroring(mine, [], []);
  await view.getByText("Elige dónde escribir los archivos.").waitFor();
  await press(view, "Elegir dónde escribir");
  await eventually(() => mine.asked("places.ask").length === 1, "it is asked for");
  await told(mine, view, "places.list", [target({ title: "Notas" })]);
  await view.getByText("Los archivos van en «Notas».").waitFor();
  await press(view, "Empezar");
  await eventually(() => mine.asked("mirror.set").length === 1, "it starts");

  await told(mine, view, "mirror.list", [card({ said: "Al día" }, "Viaje.md")]);
  await view.getByRole("listitem").getByText("Viaje.md").waitFor();
  await view.getByText("Al día", { exact: true }).waitFor();
  assert.equal(await view.getByRole("button", { name: "Empezar" }).count(), 0);

  await press(view, "Detener");
  await eventually(() => mine.asked("mirror.drop").length === 1, "it stops");
  await told(mine, view, "mirror.list", []);
  await view.getByRole("button", { name: "Empezar" }).waitFor();
});
