import { readFileSync } from "node:fs";
import { join } from "node:path";

const SHEETS = ["page.css", "callouts.css", "code.css", "tables.css"];
const SCOPE = ":where(.tisty-words)";

// What docs.draw writes, and nothing of the page it is lifted from: its paper, its editor and the cards of tasks stay behind.
const CLASSES =
  /^(?:blank|callout|card(?:-blurb|-go|-meta|-name|-tile)?|check|code|doc-card|fn-label|fnref|footnote|glyph|hljs-[\w-]+|html-source|ico(?:-[a-z]+)?|is-(?:audio|file|video)|kind|math|media(?:-name|-player|-state)?|plugin-block|ref|refdef(?:-label|-to)?|signer|solid|sticky-pin|table|tag|task|whole)$/;
const OTHERS = /(?<![\w.#:"=-])(?:html|body|button|iframe|input|textarea)(?![\w-])|:root|::selection|:focus|\[(?:data-(?:at|designed|change|too-many)|aria-sort|hidden)/;

// What only the HTML of a pin asks for, in its own styles.
const ASKED = ["--tisty-idea-needle"];

const BASE = `${SCOPE} {
  color: var(--tisty-ink, CanvasText);
  font-size: var(--tisty-size, 15px);
  line-height: 1.65;
  overflow-wrap: break-word;
}
${SCOPE} [data-entry] > :first-child {
  margin-top: 0;
}
${SCOPE} [data-entry] > :last-child {
  margin-bottom: 0;
}
${SCOPE} a[data-link] {
  cursor: pointer;
}
`;

/** The rules at the top of a sheet, as their selectors and what they set. What is nested in another, as for print, is left out. */
export function rulesOf(css) {
  const text = css.replaceAll("\r\n", "\n").replace(/\/\*[\s\S]*?\*\//g, "");
  const rules = [];
  let depth = 0;
  let from = 0;
  let opened = 0;
  for (let at = 0; at < text.length; at += 1) {
    if (text[at] === "{") {
      if (depth === 0) opened = at;
      depth += 1;
    } else if (text[at] === "}") {
      depth -= 1;
      if (depth > 0) continue;
      const head = text.slice(from, opened).trim();
      if (!head.startsWith("@")) rules.push({ selectors: listed(head), body: text.slice(opened + 1, at).trim() });
      from = at + 1;
    }
  }
  if (depth !== 0) throw new Error("a style sheet ends inside one of its rules");
  return rules;
}

function listed(head) {
  const all = [];
  let depth = 0;
  let from = 0;
  for (let at = 0; at < head.length; at += 1) {
    if ("([".includes(head[at])) depth += 1;
    else if (")]".includes(head[at])) depth -= 1;
    else if (head[at] === "," && depth === 0) {
      all.push(head.slice(from, at));
      from = at + 1;
    }
  }
  return [...all, head.slice(from)].map((one) => one.replace(/\s+/g, " ").trim());
}

export const lent = (selector) =>
  !OTHERS.test(selector) && [...selector.replace(/"[^"]*"|:not\([^)]*\)/g, "").matchAll(/\.([A-Za-z_][\w-]*)/g)].every(([, name]) => CLASSES.test(name));

const colorsIn = (rules, selector) =>
  new Map(
    rules
      .filter(({ selectors }) => selectors.length === 1 && selectors[0] === selector)
      .flatMap(({ body }) => [...body.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map(([, name, value]) => [name, value])),
  );

const setting = (scope, all) => (all.length ? `${scope} {\n${all.map(([name, value]) => `  ${name}: ${value};`).join("\n")}\n}\n` : "");

// As the formatter of the template breaks it.
const WIDEST = 100;
const scoped = (one) => {
  const line = `${SCOPE} ${one}`;
  return line.length + " {".length > WIDEST ? `${SCOPE}\n  ${one}` : line;
};

/** The style of what docs.draw gives, as one sheet that touches nothing outside it. `worn` are the colours a frame already has. */
export function wordsCss(sheets, tokens, worn) {
  const rules = sheets.flatMap(rulesOf).flatMap(({ selectors, body }) => {
    const kept = selectors.filter(lent);
    return kept.length ? [`${kept.map(scoped).join(",\n")} {\n  ${body}\n}\n`] : [];
  });
  const css = rules.join("");
  const own = new Set([...css.matchAll(/(--[\w-]+):/g)].map(([, name]) => name));
  const asked = css.includes(".sticky-pin") ? ASKED : [];
  const missing = [...new Set([...asked, ...[...css.matchAll(/var\((--[\w-]+)\)/g)].map(([, name]) => name)])].filter((name) => !own.has(name) && !worn.has(name)).sort();
  const all = rulesOf(tokens);
  const [light, dark] = [":root", '[data-theme="dark"]'].map((one) => colorsIn(all, one));
  const lost = missing.filter((name) => !light.has(name));
  if (lost.length) throw new Error(`words.css needs ${lost.join(", ")}, which no frame has and tokens.css does not say`);
  const held = (from) => missing.filter((name) => from.has(name)).map((name) => [name, from.get(name)]);
  return `/* How what docs.draw gives looks, inside an element of class tisty-words. A class of yours always wins.
   Written by scripts/plugin-kit.mjs from the styles of Tisty's page: do not edit. */
${setting(SCOPE, held(light))}${setting(`:where([data-theme="dark"]) ${SCOPE}`, held(dark))}${css}${BASE}`;
}

const OF_THE_LOOK = ["urgent", "lift", "shade", "block", "on-accent", "size"];

export function wordsIn(root) {
  const src = join(root, "packages", "tisty-sheet", "src");
  const read = (name) => readFileSync(join(src, name), "utf8");
  const look = readFileSync(join(root, "app", "src", "plugins", "kept", "look.ts"), "utf8");
  const said = (name) => {
    const list = new RegExp(`const ${name}[^=]*= \\[([^\\]]*)\\]`).exec(look)?.[1];
    if (!list) throw new Error(`look.ts no longer says ${name}`);
    return [...list.matchAll(/"([^"]+)"/g)].map(([, one]) => one);
  };
  const worn = [...said("THEME_TOKENS"), ...said("HUE_TOKENS").map((hue) => `hue-${hue}`), ...OF_THE_LOOK];
  return wordsCss(SHEETS.map(read), read("tokens.css"), new Set(worn.map((name) => `--tisty-${name}`)));
}
