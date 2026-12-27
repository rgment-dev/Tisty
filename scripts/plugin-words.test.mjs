import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { lent, rulesOf, wordsCss, wordsIn } from "./plugin-words.mjs";

const TOKENS = ':root {\n  --tisty-cast: #111;\n}\n[data-theme="dark"] {\n  --tisty-cast: #eee;\n}\n';
const WORN = new Set(["--tisty-ink"]);

test("a sheet is cut by its rules, and what is nested in another is left out", () => {
  const all = rulesOf("/* a { */\nh1,\nli > :is(ul, ol) {\n  color: red;\n}\n@media print {\n  h2 {\n    color: blue;\n  }\n}\nh3 {\n  margin: 0;\n}\n");
  assert.deepEqual(
    all.map((one) => one.selectors),
    [["h1", "li > :is(ul, ol)"], ["h3"]],
  );
  assert.throws(() => rulesOf("h1 { color: red;"), /ends inside/);
});

test("only what docs.draw writes is styled, never the page around it", () => {
  for (const one of ["h1", "li.task > .check", "figure.code figcaption", ".hljs-title", "li.task > .check ~ :not(ul, .check, .to-part)", 'blockquote[data-callout="idea"]', 'blockquote[data-callout="idea"][data-pin="1"]', ".doc-card.is-file", ".media.is-video :is(video, .media-state)"]) assert.ok(lent(one), one);
  for (const one of ["html.dark", "body", ".page > p", ".doc-card.is-gone", ".doc-card .chip", ".card-more", "figure.code[data-at] > pre", ":focus-visible", ".widget-bar button", "li.task .cm-check"])
    assert.ok(!lent(one), one);
});

test("every rule stays inside its element, and brings the colours no frame has, in light and in dark", () => {
  const css = wordsCss(["h1,\nbody {\n  color: var(--tisty-ink);\n}\n.tag {\n  background: var(--tisty-cast);\n}\n"], TOKENS, WORN);
  assert.match(css, /:where\(\.tisty-words\) h1 \{\n {2}color/);
  assert.ok(!css.includes("body"));
  assert.match(css, /:where\(\.tisty-words\) \{\n {2}--tisty-cast: #111;/);
  assert.match(css, /:where\(\[data-theme="dark"\]\) :where\(\.tisty-words\) \{\n {2}--tisty-cast: #eee;/);
  assert.ok(!css.includes("--tisty-ink:"));
});

test("a colour nobody says stops it", () => {
  assert.throws(() => wordsCss(["p {\n  color: var(--tisty-lost);\n}\n"], TOKENS, WORN), /--tisty-lost/);
});

test("the sheet of today begins each of its rules at its own element", () => {
  const css = wordsIn(fileURLToPath(new URL("..", import.meta.url)));
  for (const { selectors } of rulesOf(css)) for (const one of selectors) assert.match(one, /^(?::where\(\[data-theme="dark"\]\) )?:where\(\.tisty-words\)(?: |$)/);
});
