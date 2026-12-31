import { spawnSync } from "node:child_process";
import { cpSync, existsSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

// The samples carry only what is theirs: here each one gets the template and the kit of the next minor, as an author's plugin would have them.
const ROOT = fileURLToPath(new URL("..", import.meta.url));
const SAMPLES = join(ROOT, "samples", "plugins");
const TEMPLATE = join(ROOT, "npm", "create-plugin", "template");
const ROOM = join(ROOT, "target", "samples");
const KIT = join(ROOM, "sdk");
const NOT_ITS_OWN = new Set(["CHANGELOG.md", "locales", "manifest.json", "node_modules", "package", "README.md", "sdk", "src", "tests"]);

const named = process.argv.slice(2);
const all = existsSync(SAMPLES) ? readdirSync(SAMPLES).filter((one) => existsSync(join(SAMPLES, one, "manifest.json"))) : [];
const unknown = named.filter((one) => !all.includes(one));
if (unknown.length > 0) {
  console.error(`no sample is called ${unknown.join(", ")}: node scripts/check-samples.mjs [${all.join(" | ")}]`);
  process.exit(2);
}

if (all.length === 0) {
  console.log("ok there is no sample to check yet");
  process.exit(0);
}

rmSync(ROOM, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
const wrote = spawnSync(process.execPath, [join(ROOT, "scripts", "plugin-kit.mjs"), "--next", KIT], { cwd: ROOT, stdio: "inherit" });
if (wrote.status !== 0) process.exit(1);

function laid(id) {
  const folder = join(ROOM, id);
  for (const one of readdirSync(TEMPLATE)) if (!NOT_ITS_OWN.has(one)) cpSync(join(TEMPLATE, one), join(folder, one), { recursive: true });
  cpSync(KIT, join(folder, "sdk"), { recursive: true });
  cpSync(join(SAMPLES, id), folder, { recursive: true });
  lay(join(folder, "sdk"));
  const template = JSON.parse(readFileSync(join(TEMPLATE, "package.json"), "utf8")).name;
  const { version } = JSON.parse(readFileSync(join(folder, "manifest.json"), "utf8"));
  for (const one of ["package.json", "package-lock.json"]) {
    const said = JSON.parse(readFileSync(join(folder, one), "utf8").replaceAll(template, `tisty-plugin-${id}`));
    if (said.version) said.version = version;
    if (said.packages?.[""]?.version) said.packages[""].version = version;
    writeFileSync(join(folder, one), `${JSON.stringify(said, null, 2)}\n`);
  }
  return folder;
}

// Tisty reads each package as it will with the next minor on, and not only as an author's own check can.
process.env.TISTY_FLAGS = "plugin_api_next";
const { checked, judgedBy } = await import(pathToFileURL(join(KIT, "check.mjs")).href);
const { lay } = await import(pathToFileURL(join(KIT, "kit.mjs")).href);
const judge = judgedBy("cargo", ["run", "-q", "-p", "tisty-check-plugin", "--"], ROOT);
const wrong = [];
for (const id of named.length > 0 ? named : all) {
  console.log(`\n== ${id}`);
  const { failed } = await checked(laid(id), { judge });
  if (failed.length > 0) wrong.push(`${id}: ${failed.length} to fix`);
}
if (wrong.length > 0) {
  for (const one of wrong) console.error(`x  ${one}`);
  process.exit(1);
}
console.log("\nok each sample passes what its author would run, and Tisty takes it");
