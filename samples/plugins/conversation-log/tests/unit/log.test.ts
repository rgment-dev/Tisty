import assert from "node:assert/strict";
import { test } from "node:test";
import { docOf, fileOf, may, sourceOf, titleOf } from "../../src/core/log.ts";
import { shapedOf } from "../../src/core/messages.ts";
import { wordsIn } from "../../src/words/index.ts";
import { card, DOC, line, source, unnamed } from "../log.ts";

const textOf = (...lines: string[]) => shapedOf(`${lines.join("\n")}\n`).items[0]?.text;

test("what the person said is a quote, line by line, and the answer is as it was", () => {
  const text = textOf(line("user", "Hello\n\nthere"), line("assistant", "**Hi**\n"));
  assert.equal(text, "> Hello\n>\n> there\n\n**Hi**\n\n");
});

test("line ends of Windows and what a terminal wrote come out clean", () => {
  assert.equal(textOf(line("user", "a\r\nb\rc")), "> a\n> b\n> c\n\n");
  assert.equal(textOf(line("assistant", "\u001b[31mred\u0000\tand")), "[31mred\tand\n\n");
  assert.equal(textOf('{"role":"assistant","text":"Hi \\ud83d"}'), "Hi\n\n");
  assert.equal(textOf(line("assistant", "Hi 😀")), "Hi 😀\n\n");
});

test("a line that holds no message is left out", () => {
  const odd = [
    "",
    "{cut",
    "null",
    "7",
    '{"role":"tool"}',
    '{"role":"user","text":3}',
    line("tool", "x"),
  ];
  assert.equal(textOf(...odd, line("user", "  "), line("user", "Hello")), "> Hello\n\n");
  assert.deepEqual(shapedOf("").items, []);
  assert.deepEqual(shapedOf(`${line("tool", "x")}\n`).items, []);
});

test("a file cut in two reads the same as whole", () => {
  const [one, other] = [`${line("user", "Hello")}\n`, `${line("assistant", "Hi")}\n`];
  const text = (piece: string) => shapedOf(piece).items[0]?.text ?? "";
  assert.equal(text(one) + text(other), text(one + other));
});

test("a file that ends its lines as Windows does reads the same", () => {
  const lines = [line("user", "Hello"), line("assistant", "Hi")];
  assert.equal(
    shapedOf(lines.join("\r\n")).items[0]?.text,
    shapedOf(lines.join("\n")).items[0]?.text,
  );
});

test("the folder is the last one chosen for it, and each file is named without its ending", () => {
  const out = source({ uses: ["out"] });
  assert.equal(sourceOf([source({ place: "a" }), source({ place: "b" }), out])?.place, "b");
  assert.equal(sourceOf([source({ kind: "files" }), out]), null);
  assert.deepEqual([fileOf(card()), titleOf(card())], ["2026/trip.jsonl", "trip"]);
  assert.equal(titleOf(card({ ends: [] })), "");
  assert.equal(fileOf(unnamed("a.md")), null);
  assert.deepEqual([docOf(card()), docOf(card({ of: null }))], [DOC, null]);
  assert.equal(may([card()], "place"), false);
});

test("it speaks each language of Tisty, and English in one it does not know", () => {
  assert.deepEqual(
    ["en", "es-CL", "fr", "de"].map((one) => wordsIn(one).bring),
    ["Bring them", "Traerlas", "Les apporter", "Bring them"],
  );
  for (const one of ["en", "es", "fr"])
    for (const say of Object.values(wordsIn(one).source)) assert.match(say("Notas"), /Notas/);
});
