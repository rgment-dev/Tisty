import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { answers, card, changed, DOC, reading, said, TASK } from "../talk.ts";

const LINKED = "2026-01-02-budget.md";
const WORDS = `# El viaje\n\n![Comprar los pasajes](tisty:task/${TASK})\n\nVer [el presupuesto](tisty:doc/${LINKED}).\n`;

test("a person talks about a document with tasks and references, and the plugin only says which one", async (t) => {
  let isOpen = false;
  const about = { of: { doc: DOC }, title: "El viaje" };
  const mine = await tisty(t, {
    language: "es",
    answers: {
      ...answers,
      "talks.open": ({ of }) => {
        assert.deepEqual(of, { doc: DOC });
        isOpen = true;
        return answers["talks.open"];
      },
      "docs.get": () => assert.fail(`nobody asked for what it says: ${WORDS}`),
      "tasks.get": () => assert.fail("nobody asked for its tasks"),
      "links.getCard": () => assert.fail("nobody asked for its references"),
    },
  });
  assert.ok(await mine.command("talk", { doc: DOC }));
  await eventually(() => mine.asked("ui.open").length === 1, "the view is shown beside");

  const view = await mine.open("view.html", { near: DOC });
  await changed(mine, view, "talks.list", { items: isOpen ? [card(about)] : [], next: null });
  const tool = { kind: "tool", does: "read", step: "done", diffs: [], output: null } as const;
  await changed(
    mine,
    view,
    "talks.get",
    reading([
      { kind: "sent", id: "1", text: "¿Qué falta para el viaje?", mine: false },
      { ...tool, id: "2", title: "Lee el presupuesto", paths: [LINKED] },
      said("3", "Faltan los pasajes, y el presupuesto alcanza."),
    ]),
  );
  await view.getByRole("heading", { name: "El viaje" }).waitFor();
  await view.getByText("Lee el presupuesto · hecho").waitFor();
  await view.getByText("Faltan los pasajes, y el presupuesto alcanza.").waitFor();

  const used = new Set(mine.calls.map(({ method }) => method));
  assert.deepEqual([...used].sort(), ["live.watch", "mirror.list", "talks.open", "ui.open"]);
});
