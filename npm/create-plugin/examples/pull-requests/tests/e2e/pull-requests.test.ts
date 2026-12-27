import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { failing, pull, SETTINGS, says } from "../github.ts";
import { looked, marks } from "../looks.ts";

test("a person gets a task for each labelled pull request, and mends an expired token", async (t) => {
  const github = { open: [pull(1, "Arreglar la reja"), pull(2, "Pintar la cerca")], accepts: true };
  const tasks = new Map<string, string>();
  const mine = await tisty(t, {
    language: "es",
    answers: {
      "settings.get": SETTINGS,
      "network.fetch": () => (github.accepts ? says(github.open) : failing(401)),
      "tasks.create": ({ title, source = "" }) => {
        const created = !tasks.has(source);
        if (created) tasks.set(source, title);
        return { id: source, created };
      },
    },
  });

  const index = await mine.open("index.html");
  await looked(mine, 1);
  const view = await mine.open("view.html");
  await view.getByText("2 pull requests abiertos tienen la etiqueta").waitFor();

  github.open.push(pull(5, "Regar las plantas"));
  await view.getByRole("button", { name: "Comprobar ahora" }).click();
  await view.getByText("3 pull requests abiertos tienen la etiqueta").waitFor();
  assert.deepEqual(
    [...tasks.values()],
    ["Arreglar la reja (#1)", "Pintar la cerca (#2)", "Regar las plantas (#5)"],
  );

  github.accepts = false;
  await view.getByRole("button", { name: "Comprobar ahora" }).click();
  await view.getByRole("alert").getByText("GitHub no aceptó el token.").waitFor();

  github.accepts = true;
  await mine.ask(index, "settings.changed", {});
  await eventually(() => marks(mine).at(-1) === 0, "the new token is accepted");
  const again = await mine.open("view.html");
  await again.getByText("3 pull requests abiertos tienen la etiqueta").waitFor();
  assert.equal(await again.getByRole("alert").count(), 0);
  assert.equal(tasks.size, 3);
});
