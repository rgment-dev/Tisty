import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { answers, press, reading, said } from "../talk.ts";

test("a person starts a conversation, follows the answer and closes it", async (t) => {
  const mine = await tisty(t, { answers, language: "es" });
  const view = await mine.open("view.html");
  await mine.change(view, "talks.list", { items: [], next: null });
  await view.getByText("Todavía no tienes conversaciones.").waitFor();

  await press(view, "Iniciar una conversación");
  const state = { state: "working" } as const;
  await mine.change(view, "talks.get", reading([], state));
  await view.getByText("El agente está trabajando…").waitFor();

  const more = reading(
    [
      { kind: "earlier", id: "0", text: "Hola de ayer" },
      { kind: "sent", id: "1", text: "¿Qué cambió?", mine: false, things: 0 },
      { kind: "thought", id: "2", text: "Miro el archivo" },
      { kind: "plan", id: "3", steps: [{ text: "Leer viaje.md", step: "running" }] },
      {
        kind: "tool",
        id: "4",
        title: "Cambia viaje.md",
        does: "change",
        step: "done",
        paths: ["viaje.md"],
        diffs: [{ path: "viaje.md", was: "lunes", now: "martes" }],
        output: "listo",
      },
      { kind: "usage", id: "5", used: 10, size: 100 },
      { kind: "notice", id: "6", text: "Se conectó el agente." },
      said("7", "Cambió"),
    ],
    state,
  );
  await mine.change(view, "talks.get", more, { kind: "more" });
  await view.getByText("Hola de ayer").waitFor();
  await view.getByText("Leer viaje.md · en curso").waitFor();
  await view.getByText("viaje.md", { exact: true }).click();
  await view.getByText("martes").waitFor();

  await mine.change(view, "talks.get", reading([said("7", "Cambió el día.")]), { kind: "more" });
  await view.getByText("Cambió el día.").waitFor();
  await view.getByText("Espera tu mensaje.").waitFor();
  assert.ok(await view.getByText("martes").isVisible());
  assert.equal(await view.getByRole("button", { name: "Citar" }).count(), 1);

  await press(view, "Cerrar la conversación");
  await eventually(() => mine.asked("talks.close").length === 1, "it is closed");
  await mine.change(view, "talks.get", null, { kind: "over" });
  await view.getByText("Cerrada.").waitFor();
  await view.getByText("Cambió el día.").waitFor();
  assert.equal(await view.getByRole("button", { name: "Detener" }).count(), 0);
});
