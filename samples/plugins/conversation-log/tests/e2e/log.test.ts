import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { answers, card, DOC, press } from "../log.ts";

test("a person brings their conversations, opens one and stops it", async (t) => {
  const mine = await tisty(t, { answers, language: "es" });
  const view = await mine.open("view.html");
  await view.getByText("Vienen de «Logs».").waitFor();
  await press(view, "Traerlas");
  await view.getByRole("status").getByText("Ya vienen").waitFor();

  const items = [card({ said: "Al día" }), card({ said: "Al día" }, "2026/casa.jsonl")];
  await mine.change(view, "mirror.list", { items, next: null });
  assert.equal(await view.getByRole("listitem").count(), 2);
  await press(view, "trip");
  await eventually(() => mine.asked("ui.open").length === 1, "it opens");
  assert.deepEqual(mine.asked("ui.open")[0]?.args, { kind: "doc", id: DOC });

  await press(view, "Detener");
  await eventually(() => mine.asked("mirror.drop").length === 1, "it stops");
  assert.deepEqual(mine.asked("mirror.drop")[0]?.args, { mirror: "conversations" });
});
