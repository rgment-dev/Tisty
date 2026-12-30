import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { answers, press, reading, said, sent } from "../talk.ts";

test("a person asks, follows the answer, keeps it and ends the conversation", async (t) => {
  const mine = await tisty(t, { answers, language: "es" });
  const view = await mine.open("view.html");
  await view.getByRole("textbox", { name: "¿Qué quieres preguntar?" }).fill("¿Por qué hay mareas?");
  await press(view, "Preguntar");
  await view.getByText("Espera una pregunta").waitFor();

  const question = sent("1", "¿Por qué hay mareas?");
  await mine.change(view, "talks.get", reading([question], { state: "working" }));
  await view.getByText("El agente está contestando…").waitFor();
  await mine.change(view, "talks.get", reading([said("2", "Por la **luna**.")]), { kind: "more" });
  await view.getByText("Por la **luna**.").waitFor();

  await press(view, "Guardar como documento");
  await view.getByText("La respuesta ya es un documento.").waitFor();
  assert.deepEqual(mine.asked("docs.create")[0]?.args, {
    text: "# ¿Por qué hay mareas?\n\nPor la **luna**.\n",
  });

  await press(view, "Terminar la conversación");
  await eventually(() => mine.asked("talks.close").length === 1, "it is ended");
  await mine.change(view, "talks.get", null, { kind: "over" });
  assert.equal(await view.getByRole("button", { name: "Terminar la conversación" }).count(), 0);
  assert.ok(await view.getByText("Por la **luna**.").isVisible());
});
