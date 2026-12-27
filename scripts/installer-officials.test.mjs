import assert from "node:assert/strict";
import { test } from "node:test";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fixed, judged, OFFICIALS, officialsIn } from "./installer-officials.mjs";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

test("the plugins of each path are found with / and \\ and $PLUGINSDIR is ignored", () => {
  const found = officialsIn([
    "plugins/brainsty/manifest.json",
    "plugins\\loose.json",
    "plugins\\brainsty\\deep\\view.js",
    "$PLUGINSDIR/System.dll",
    "resources/guide/en.md",
    "tisty.exe",
  ]);
  assert.deepEqual([...found.keys()], ["brainsty"]);
  assert.deepEqual(found.get("brainsty"), ["manifest.json", "deep/view.js"]);
});
const carrying = (ids) => ["tisty.exe", ...ids.map((id) => `plugins/${id}/manifest.json`)];

test("the officials are the five", () => {
  assert.deepEqual(OFFICIALS, ["agents", "brainsty", "diagrams", "diary", "ideas"]);
});
test("the five whole passes", () => {
  assert.equal(judged(carrying(OFFICIALS), OFFICIALS).ok, true);
});
test("with none fixed, an installer with none passes, and one that carries any fails and names it", () => {
  assert.equal(judged(["tisty.exe"], []).ok, true);
  const { ok, said } = judged(carrying(["diary"]), []);
  assert.equal(ok, false);
  assert.match(said, /diary/);
});
test("where the five are asked for, none fails", () => assert.equal(judged(["tisty.exe"], OFFICIALS).ok, false));
test("one missing fails and names it", () => {
  const { ok, said } = judged(carrying(OFFICIALS.filter((id) => id !== "diary")), OFFICIALS);
  assert.equal(ok, false);
  assert.match(said, /diary/);
  assert.doesNotMatch(said, /ideas/);
});
test("one with files but no manifest fails and names it", () => {
  const rest = carrying(OFFICIALS.filter((id) => id !== "diary"));
  const { ok, said } = judged([...rest, "plugins/diary/view.js"], OFFICIALS);
  assert.equal(ok, false);
  assert.match(said, /diary/);
  assert.doesNotMatch(said, /ideas/);
});
test("a strange one fails and names it", () => {
  const { ok, said } = judged(carrying([...OFFICIALS, "kanban"]), OFFICIALS);
  assert.equal(ok, false);
  assert.match(said, /kanban/);
});
test("an empty listing fails, whatever is asked for", () => {
  for (const wanted of [[], OFFICIALS]) assert.equal(judged([], wanted).ok, false);
});
test("only officials are fixed", () => {
  assert.deepEqual(fixed().filter((id) => !OFFICIALS.includes(id)), []);
});

test("a stable version is built with the five or not at all, on every system, and a candidate with those fixed", () => {
  const named = read("crates/tisty-plugin/src/bundled.rs").match(/ALL_OF_THEM: &str = "(\w+)"/)[1];
  const release = read(".github/workflows/release.yml");
  const [everywhere] = release.split(/^jobs:$/m);
  const stableAlone = "${{ startsWith(github.ref, 'refs/tags/v') && !contains(github.ref_name, '-') && '1' || '' }}";
  assert.ok(everywhere.split(/\r?\n/).includes(`  ${named}: ${stableAlone}`));
  assert.equal(release.split(`${named}:`).length, 4, "no job may take it back");
  const firstCandidates = "${{ startsWith(github.ref, 'refs/tags/v1.61.0-') && '1' || '' }}";
  assert.ok(everywhere.split(/\r?\n/).includes(`  WITHOUT_OFFICIALS: ${firstCandidates}`));
  for (const carried of ['"$CARGO_TARGET_DIR"/release/bundle/nsis/*-setup.exe', "dist-msix/*.msix"]) {
    assert.ok(release.includes(`node scripts/installer-officials.mjs \${${named}:+--all} ${carried}`), carried);
  }
  for (const script of ["app/src-tauri/build.rs", "crates/tisty-cli/build.rs"]) {
    const text = read(script);
    assert.match(text, /env::var\(ALL_OF_THEM\)/, script);
    assert.match(text, /rerun-if-env-changed=\{ALL_OF_THEM\}/, script);
  }
});

test("with the five fixed, a first candidate is left with none and any other version brings them", () => {
  const [, step] = read(".github/actions/officials/action.yml").split(/run: \|\r?\n/);
  const pins = `{ ${OFFICIALS.map((id) => `"${id}": {}`).join(", ")} }`;
  const home = mkdtempSync(join(tmpdir(), "officials-"));
  const at = join(home, "app/src-tauri/officials.json");
  mkdirSync(join(home, "app/src-tauri"), { recursive: true });
  const left = (without) => {
    writeFileSync(at, pins);
    const env = { ...process.env, WITHOUT_OFFICIALS: without };
    const ran = spawnSync("bash", ["-eo", "pipefail", "-c", `cargo() { echo brought; }\n${step.replaceAll("\r", "")}`], {
      cwd: home,
      env,
      encoding: "utf8",
    });
    assert.equal(ran.status, 0, ran.stderr);
    return { fixed: Object.keys(JSON.parse(readFileSync(at, "utf8"))), brought: ran.stdout.includes("brought") };
  };
  try {
    assert.deepEqual(left("1"), { fixed: [], brought: false });
    assert.deepEqual(left(""), { fixed: OFFICIALS, brought: true });
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});
