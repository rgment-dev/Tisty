import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export const IDS = ["agents", "brain", "brainsty", "diagrams", "diary", "ideas"];
const ID = `(?:${IDS.join("|")})`;
const QUOTED = `["'\`]${ID}["'\`]`;
const IDENTITY = "(?:\\b(?:id|plugin|pluginId|plugin_id)\\b|\\.(?:id|plugin)\\b)(?:\\(\\))?(?:\\.as_str\\(\\))?";

const DECIDES = [
  new RegExp(`${IDENTITY}\\s*[=!]==?\\s*${QUOTED}`),
  new RegExp(`${QUOTED}\\s*[=!]==?\\s*[\\w.]*${IDENTITY}`),
  new RegExp(`\\b(?:pluginCall|pluginViewKey|plugin_call)\\(\\s*${QUOTED}`),
  new RegExp(`["'\`]plugin:${ID}[/"'\`]`),
  new RegExp(`\\[[^\\]]*${QUOTED}[^\\]]*\\]\\.(?:includes|contains)\\([^)]*${IDENTITY}`),
  new RegExp(`\\bmatches!\\([^,]*${IDENTITY}[^,]*,[^)]*${QUOTED}`),
  new RegExp(`${IDENTITY}\\.starts(?:With|_with)\\(\\s*${QUOTED}`),
  new RegExp(`\\b[A-Z][A-Z0-9_]*(?:\\[|\\.(?:has|get|contains)\\()[^\\])]*\\b(?:plugin|owner|record|manifest)\\.id\\b`),
  new RegExp(`\\.named\\s*[=!]==?\\s*${QUOTED}|\\bnamed:\\s*${QUOTED}`),
  /\b(?:useWent|hasWent|useWhereabouts)\(/,
  /(?<!\bfn )\bcame_with_tisty\(/,
  /(?<!\bconst )\bOFFICIAL_ICONS\b/,
];

const NAMED = new RegExp(`\\b(?:const|static|let)\\s+([A-Z][A-Z0-9_]*)\\b[^=\\n]*=\\s*${QUOTED}\\s*;`, "g");
const PLUGIN_NAME = /_PLUGIN(?:_ID)?$|^PLUGIN_/;
const LISTED = /\b(?:const|static)\s+[A-Z][A-Z0-9_]*\b[^=\n]*=([^;]*);/g;
const CHOOSES = new RegExp(`\\b(?:match|switch)\\b.*${IDENTITY}`);
const ARM = new RegExp(`^\\s*(?:case\\s+${QUOTED}|${QUOTED}(?:\\s*\\|\\s*${QUOTED})*\\s*=>)`);
const ARMS_WITHIN = 12;
const IDS_THAT_MAKE_A_LIST = 3;
const ONLY_A_PLUGIN = "brainsty";

export const ALLOWED = [
  { file: "crates/tisty-plugin/src/lib.rs", has: "RESERVED_IDS", why: "Trust: no other plugin may carry the id of an official." },
  { file: "app/src/ui/WelcomePlugins.tsx", has: "const FIVE", why: "Welcome: the officials it introduces, each with its own words." },
  { file: "crates/tisty-plugin/src/bundled.rs", has: "OFFICIALS", why: "The installer's package: which copies it carries, and none left out unseen." },
  { file: "app/src/plugins/captures.ts", has: '"plugin:ideas/idea"', why: "Capture: the mode that the shortcut for an idea opens, which Tisty keeps." },
  { file: "app/src/plugins/host.ts", has: 'DIAGRAMS_PLUGIN = "diagrams"', why: "Choice: names the official that the picker puts first." },
  { file: "app/src/plugins/MermaidPicker.tsx", has: "one.id === DIAGRAMS_PLUGIN", why: "Choice: names the official first among those that draw the same block." },
  { file: "app/src/plugins/carrying.ts", has: "BRAIN_PLUGIN", why: "Update: copies once what the person chose in the brain view of 1.60 and before." },
  { file: "app/src-tauri/src/plugin_capture.rs", has: 'one.plugin == "ideas"', why: "Capture: the mode that the shortcut for an idea opens; with no plugin to take it, the shortcut opens nothing." },
  { file: "app/src/plugins/whereabouts.ts", has: "useWent(id)", why: "Notice: where an official stands. Only what is of the agents still asks." },
  { file: "app/src/plugins/AgentsCardAway.tsx", has: 'useWhereabouts("agents")', why: "Agents: says on their card why its plugin is shut." },
  { file: "app/src/plugins/agentsWork.ts", has: '("agents")', why: "Agents: whether what Tisty still draws of them is there." },
  { file: "app/src/agentsHiding.ts", has: 'hasWent("agents")', why: "Agents: hiding their folder asks nothing once their plugin went." },
  { file: "app/src/agentsMoving.ts", has: 'hasWent("agents")', why: "Agents: moving into their folder asks nothing once their plugin went." },
  { file: "app/src/docMenus.ts", has: 'hasWent("agents")', why: "Agents: their folder has the menu of any other once their plugin went." },
  { file: "app/src/usePapers.ts", has: 'hasWent("agents")', why: "Agents: deleting in their folder asks nothing more once their plugin went." },
  { file: "app/src/ui/AgentsKeeper.tsx", has: 'useWent("agents")', why: "Agents: nothing is kept of them once their plugin went." },
  { file: "app/src/ui/DistroAgents.tsx", has: 'useWent("agents")', why: "Agents: those of another system go with their plugin." },
  { file: "app/src/ui/Docs.tsx", has: 'useWent("agents")', why: "Agents: their document wears no card once their plugin went." },
  { file: "app/src/ui/Folder.tsx", has: 'useWent("agents")', why: "Agents: their folder is any other once their plugin went." },
  { file: "app/src/ui/Tree.tsx", has: '("agents")', why: "Agents: their folder is any other once their plugin went." },
  { file: "app/src/ui/SideRail.tsx", has: "OFFICIAL_ICONS.agents", why: "Agents: the icon of their folder before there is one." },
  { file: "app/src/ui/Tree.tsx", has: "OFFICIAL_ICONS.agents", why: "Agents: the icon of their folder before there is one." },
  { file: "app/src/ui/Tree.tsx", has: "OFFICIAL_ICONS.ideas", why: "Debt: the row of Ideas, only with a plugin open for it, until the plugin draws the row." },
  { file: "app/src/ui/Tree.tsx", has: "OFFICIAL_ICONS.diary", why: "Debt: the row of the diary, only with a plugin open for it, until the plugin draws the row." },
  { file: "app/src/officialWords.ts", has: "OFFICIAL_ICONS", why: "Welcome: a line for each official that has an icon." },
  { file: "app/src/ui/WelcomePlugins.tsx", has: "OFFICIAL_ICONS[id]", why: "Welcome: the officials it introduces, each with its own icon." },
  { file: "app/src/ui/PluginRows.tsx", has: "OFFICIAL_ICONS", why: "Settings: the icon of an official in its row." },
  { file: "crates/tisty-plugin/src/lib.rs", has: "came_with_tisty(", why: "Trust: who comes with Tisty, by its id and by who reviewed it." },
  { file: "crates/tisty-plugin/src/record.rs", has: "came_with_tisty(", why: "Trust: the same, of the one installed." },
  { file: "crates/tisty-plugin/src/bundled.rs", has: "came_with_tisty(", why: "The installer's package: lets in its own copy and no other." },
  { file: "crates/tisty-plugin/src/install.rs", has: "came_with_tisty(", why: "Trust: no terms are shown for what comes with Tisty." },
  { file: "crates/tisty-plugin/src/update.rs", has: "came_with_tisty(", why: "Trust: no terms for its updates, and its copy goes back with an older Tisty." },
  { file: "app/src-tauri/src/answers/plugins.rs", has: "came_with_tisty(", why: "Trust: no terms are shown for what comes with Tisty." },
  { file: "app/src-tauri/src/answers/plugins_updates.rs", has: "came_with_tisty(", why: "Trust: whose the installer's copy is, and no terms for its updates." },
  { file: "app/src-tauri/src/answers/plugins_rows.rs", has: "came_with_tisty(", why: "Safe start: only what comes with Tisty opens after two starts that failed." },
  { file: "app/src-tauri/src/plugin_open.rs", has: "came_with_tisty(", why: "Safe start, and the process shared by what comes with Tisty." },
  { file: "app/src-tauri/src/plugin_bridge_calls.rs", has: "came_with_tisty(", why: "Debt: no pace is asked of an official, which any plugin waits for." },
  { file: "app/src-tauri/src/plugin_tasks.rs", has: "came_with_tisty(", why: "Debt: no pace is asked of an official, which any plugin waits for." },
  { file: "app/src-tauri/src/plugin_docs.rs", has: "came_with_tisty(", why: "Debt: only an official writes as the person in the types that are theirs." },
  { file: "app/src-tauri/src/plugin_lending.rs", has: "came_with_tisty(", why: "Debt: only an official draws and opens its block in a document closed to plugins." },
];

const isSource = (path) => /^(?:app\/src|app\/src-tauri\/src|crates)\/.+\.(?:rs|tsx?)$/.test(path);
const isTest = (path) => /(?:^|\/)tests?\/|_tests?\.rs$|\.test\.tsx?$|^app\/src\/test/.test(path);

const shipped = (text) => {
  const tests = text.search(/#\[cfg\(test\)\]\s*(?:pub\s+)?mod\s+\w+\s*\{/);
  return tests < 0 ? text : text.slice(0, tests);
};

const linesOf = (text) => shipped(text).split(/\r?\n/);
const isProse = (line) => /^\s*(?:\/\/|\/\*|\*)/.test(line);
const lineAt = (text, index) => text.slice(0, index).split("\n").length;

export const namesOfOfficials = (sources) =>
  new Set(sources.flatMap(({ text }) => [...shipped(text).matchAll(NAMED)].map((found) => found[1]).filter((name) => PLUGIN_NAME.test(name))));

export const decisions = (sources) => {
  const names = namesOfOfficials(sources);
  const used = names.size ? new RegExp(`\\b(?:${[...names].join("|")})\\b`) : null;
  return sources.flatMap(({ path, text }) => {
    const lines = linesOf(text);
    const found = new Set();
    let choosing = 0;
    let importing = false;
    lines.forEach((line, at) => {
      if (isProse(line)) return;
      if (/^\s*(?:import\b|(?:pub\s+)?use\b)/.test(line)) importing = true;
      if (importing) {
        if (line.includes(";")) importing = false;
        return;
      }
      if (DECIDES.some((one) => one.test(line)) || used?.test(line)) found.add(at + 1);
      if (choosing > 0 && ARM.test(line)) found.add(at + 1);
      choosing = CHOOSES.test(line) ? ARMS_WITHIN : choosing - 1;
    });
    const whole = lines.join("\n");
    for (const listed of whole.matchAll(LISTED)) {
      const ids = new Set([...listed[1].matchAll(new RegExp(`["'](${ID})["']`, "g"))].map((one) => one[1]));
      if (ids.size >= IDS_THAT_MAKE_A_LIST && ids.has(ONLY_A_PLUGIN)) found.add(lineAt(whole, listed.index));
    }
    return [...found].sort((a, b) => a - b).map((line) => ({ path, line, said: lines[line - 1].trim() }));
  });
};

export const judged = (hits, allowed) => {
  const covers = (entry, hit) => entry.file === hit.path && hit.said.includes(entry.has);
  return {
    refused: hits.filter((hit) => !allowed.some((entry) => covers(entry, hit))),
    stale: allowed.filter((entry) => !hits.some((hit) => covers(entry, hit))),
  };
};

export const inTree = (root) => {
  const tracked = execFileSync("git", ["ls-files", "app/src", "app/src-tauri/src", "crates"], { cwd: root, encoding: "utf8" });
  const paths = tracked.split(/\r?\n/).filter((path) => isSource(path) && !isTest(path));
  if (paths.length === 0) throw new Error("git named no sources");
  const sources = paths.map((path) => ({ path, text: readFileSync(join(root, path), "utf8") }));
  return judged(decisions(sources), ALLOWED);
};

export const said = ({ refused, stale }) => [
  ...refused.map(({ path, line, said: text }) => `${path}:${line}: decides by the name of an official: ${text}`),
  ...stale.map(({ file, has }) => `${file}: allowed but no longer there: ${has}`),
];

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const wrong = said(inTree(process.cwd()));
  for (const one of wrong) console.log(one);
  process.exitCode = wrong.length ? 1 : 0;
}
