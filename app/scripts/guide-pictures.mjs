// Draws the diagrams of the guide, the help and the Markdown reference, in light and in dark: run it when one of them changes.
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build as bundled } from "vite";
import { printOf } from "../src/guide/picturePrint.ts";
import { drawnInChrome } from "./chrome.mjs";
import { guideFences, PICTURES } from "./guideFences.ts";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const WITHIN = 300_000;

const interHere = () => {
  const from = dirname(createRequire(join(app, "package.json")).resolve("@fontsource-variable/inter/wght.css"));
  return readFileSync(join(from, "wght.css"), "utf8").replaceAll(
    /url\(\.\/files\/([^)]+)\)/g,
    (_, file) => `url(data:font/woff2;base64,${readFileSync(join(from, "files", file)).toString("base64")})`,
  );
};

const FOREIGN = /<(?:script|style|a|image|use|foreignObject|animate|set)\b|\bon\w+=|href|url\((?!#)|javascript:/i;

const fences = guideFences();
const files = mkdtempSync(join(tmpdir(), "tisty-pictures-"));
try {
  await bundled({
    root: app,
    configFile: false,
    logLevel: "error",
    resolve: { alias: { "@locales": join(app, "..", "locales") } },
    build: {
      outDir: files,
      emptyOutDir: true,
      lib: { entry: join(app, "scripts", "guidePicturing.ts"), formats: ["es"], fileName: () => "drawer.js" },
    },
  });
  const drawn = await drawnInChrome(
    fences,
    files,
    `<!doctype html><html><head><meta charset="utf-8"><style>${interHere()}</style></head><body><script type="module">import("/drawer.js").then((one)=>one.drawAll()).catch((error)=>fetch("/failed",{method:"POST",body:String(error?.stack??error)}))</script></body></html>`,
    "the guide's pictures",
    WITHIN,
  );
  for (const { name, light, dark } of drawn)
    if (FOREIGN.test(light + dark)) throw new Error(`the picture ${name} reaches outside itself`);
  mkdirSync(PICTURES, { recursive: true });
  for (const one of readdirSync(PICTURES)) if (one.endsWith(".svg")) rmSync(join(PICTURES, one));
  for (const { name, light, dark } of drawn) {
    writeFileSync(join(PICTURES, `${name}.light.svg`), `${light}\n`);
    writeFileSync(join(PICTURES, `${name}.dark.svg`), `${dark}\n`);
  }
  const prints = Object.fromEntries(fences.map(({ name, source }) => [name, printOf(source)]));
  writeFileSync(join(PICTURES, "prints.json"), `${JSON.stringify(prints, null, 2)}\n`);
  console.log(`${drawn.length} diagrams drawn, in light and in dark`);
} finally {
  rmSync(files, { recursive: true, force: true });
}
