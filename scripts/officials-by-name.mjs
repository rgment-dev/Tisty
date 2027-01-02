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
  /(?<!\bfn )\bis_official\(/,
  /(?<!\bfn )\bofficial\(/,
  /\.official\b|\bif\s*\(\s*official\b|!official\b|\bofficial\s*(?:&&|\|\||\?(?![.:]))/,
  /\.provenance\b|\bprovenance\(\)|\bprovenance\s*(?:[=!]==?|[<>]=?)\s|(?:[=!]==?|(?<![=-])[<>]=?)\s*(?:\w+::)*Provenance::/,
  /(?:\bmatch|\bswitch\s*\()[^{]*\bprovenance\b|\bmatches!\([^)]*[Pp]rovenance|\bProvenance::ReviewedToChangeTisty\b|[=!]==?\s*["']reviewedToChangeTisty["']/,
  /\.together\b|\btogether:(?!\s*&?BTreeSet)/,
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
  { file: "crates/tisty-plugin/src/bundled.rs", has: "OFFICIALS", why: "The installer's package: which copies it carries, and none left out unseen." },
  { file: "app/src/plugins/running/carrying.ts", has: "BRAIN_PLUGIN", why: "Update: copies once what the person chose in the brain view of 1.60 and before." },
  { file: "app/src/officialWords.ts", has: "OFFICIAL_ICONS", why: "Welcome: a line for each official that has an icon." },
  { file: "app/src/ui/WelcomePlugins.tsx", has: "OFFICIAL_ICONS[id]", why: "Welcome: the officials it introduces, each with its own icon." },
  { file: "app/src/ui/PluginCards.tsx", has: "OFFICIAL_ICONS", why: "Settings: the icon of an official on its card, also of one removed, whose package says nothing." },
  { file: "crates/tisty-plugin/src/lib.rs", has: "RESERVED_IDS", why: "Trust: no other plugin may carry the id of an official." },
  { file: "app/src/ui/WelcomePlugins.tsx", has: "const FIVE", why: "Welcome: the officials it introduces, each with its own words." },
  { file: "app/src/plugins/kept/offered.ts", has: 'DIAGRAMS_PLUGIN = "diagrams"', why: "Choice: names the official that the picker puts first." },
  { file: "app/src/plugins/calls/blocks/MermaidPicker.tsx", has: "one.id === DIAGRAMS_PLUGIN", why: "Choice: names the official first among those that draw the same block." },
  { file: "app/src-tauri/src/answers/directory.rs", has: "sort_by_key(|one| !one.official)", why: "Debt: the directory is read with Tisty's own ahead; the window then orders it by name." },
  { file: "app/src-tauri/src/answers/directory.rs", has: "!found.opens || !found.official", why: "Trust: an entry of another account never replaces the copy that came with Tisty." },
  { file: "app/src-tauri/src/answers/directory.rs", has: "community || record.is_official()", why: "Community switch: what comes with Tisty stays on without it." },
  { file: "app/src-tauri/src/answers/directory.rs", has: "community || one.is_official()", why: "Community switch: what comes with Tisty stays on without it." },
  { file: "app/src-tauri/src/answers/directory.rs", has: "!record.is_official() && update::from_the_index", why: "Trust: whose account published it is said only of those that do not come with Tisty." },
  { file: "app/src-tauri/src/answers/directory.rs", has: "!card.official", why: "Trust: whose account published it is said only of those that do not come with Tisty." },
  { file: "app/src-tauri/src/plugins/kept/who.rs", has: 'Provenance::ReviewedToChangeTisty => "reviewedToChangeTisty"', why: "Where it came from, named for the window to say it." },
  { file: "app/src-tauri/src/plugins/running/looking.rs", has: "provenance_name(admission.provenance())", why: "Where it came from, named for the window to say it." },
  { file: "app/src-tauri/src/plugins/kept/community.rs", has: "!record.is_official() && !is_turned_off", why: "Community switch: what comes with Tisty installs and stays on without it." },
  { file: "app/src-tauri/src/plugins/running/looking.rs", has: "!admission.is_official() && !at.community", why: "Community switch: what comes with Tisty installs and stays on without it." },
  { file: "app/src-tauri/src/plugins/running/installing.rs", has: "!admission.is_official() && !community", why: "Community switch: what comes with Tisty installs and stays on without it." },
  { file: "app/src-tauri/src/plugins/running/looking.rs", has: "let official = admission.is_official()", why: "Trust: no terms are shown for what comes with Tisty." },
  { file: "app/src-tauri/src/plugins/running/installing.rs", has: "admission.provenance() == Provenance::Loose", why: "Trust: a package from a file nobody vouches for waits for the person." },
  { file: "app/src-tauri/src/plugins/running/listing.rs", has: "!record.is_official()", why: "Community switch: what comes with Tisty is shown and opens without it." },
  { file: "app/src-tauri/src/plugins/running/listing.rs", has: "provenance_name(record.provenance)", why: "Where it came from, named for the window to say it." },
  { file: "app/src-tauri/src/plugins/kept/who.rs", has: "provenance_name(record.provenance)", why: "Where it came from, named for the window to say it." },
  { file: "app/src-tauri/src/plugins/running/listing.rs", has: "official: record.is_official() && backed", why: "Where it came from, named for the window to say it." },
  { file: "app/src-tauri/src/plugins/running/updates.rs", has: "!admission.is_official() && !community", why: "Community switch: what comes with Tisty updates without it." },
  { file: "app/src-tauri/src/plugins/running/updates.rs", has: "Provenance::Loose", why: "Trust: a package from a file nobody vouches for waits for the person." },
  { file: "app/src-tauri/src/lib_isolation.rs", has: 'together: id == "other"', why: "A check of the frames' isolation, on folders it makes itself." },
  { file: "app/src-tauri/src/plugins/kept/approved.rs", has: "!record.is_official()", why: "Community switch: turning it off closes all but what comes with Tisty." },
  { file: "app/src-tauri/src/plugins/kept/synced.rs", has: "provenance == Provenance::Loose", why: "Identity: one installed by hand under a published id never reads what that one keeps." },
  { file: "app/src-tauri/src/plugins/running/capture.rs", has: "official: record.is_official()", why: "Told to the window, which names whose mode it is for any other." },
  { file: "app/src-tauri/src/plugins/running/cards.rs", has: "official: record.is_official()", why: "Told to the window, which says whose card it is for any other." },
  { file: "app/src-tauri/src/plugins/running/frame.rs", has: "together: bool", why: "One process for the frames of what comes with Tisty; any other gets its own." },
  { file: "app/src-tauri/src/plugins/running/frame.rs", has: "self.together.then(origin)", why: "One process for the frames of what comes with Tisty; any other gets its own." },
  { file: "app/src-tauri/src/plugins/running/frame.rs", has: "open.together", why: "One process for the frames of what comes with Tisty; any other gets its own." },
  { file: "app/src-tauri/src/plugins/running/open.rs", has: "together: bool", why: "One process for the frames of what comes with Tisty; any other gets its own." },
  { file: "app/src-tauri/src/plugins/kept/talks/mod.rs", has: "one.provenance.allows(rule)", why: "Trust: a package nobody reviewed never keeps the agents given to the one before." },
  { file: "app/src-tauri/src/plugins/door/lending.rs", has: "fences::reviewed(record.provenance)", why: "Trust: what the person closed goes only to one that Tisty reviewed, whoever made it." },
  { file: "app/src-tauri/src/plugins/running/open.rs", has: "together: one.together", why: "One process for the frames of what comes with Tisty; any other gets its own." },
  { file: "app/src-tauri/src/plugins/running/open.rs", has: "community || record.is_official()", why: "Community switch: what comes with Tisty opens without it." },
  { file: "app/src-tauri/src/plugins/kept/wanted.rs", has: "community || record.is_official()", why: "Community switch: what comes with Tisty is wanted without it." },
  { file: "app/src-tauri/src/plugins/asking/reviews/calls.rs", has: "provenance_name(same.map_or(gone, |record| record.provenance))", why: "Where whoever asked came from, named for the window to say it." },
  { file: "app/src-tauri/src/plugins/asking/reviews/deciding/shown.rs", has: "provenance_name(record.provenance)", why: "Where whoever proposed it came from, named for the window to say it." },
  { file: "app/src/plugins/calls/reviews/reviews.ts", has: "provenance: call.provenance", why: "Identity: where whoever asked came from, handed to the window that says it." },
  { file: "app/src/ui/ReviewNotice.tsx", has: "provenance: call.provenance", why: "Identity: where whoever asked came from, handed to the window that says it." },
  { file: "app/src-tauri/src/plugins/running/open.rs", has: "provenance_name(record.provenance)", why: "Where it came from, told to the window, and needed to claim a block." },
  { file: "app/src-tauri/src/plugins/kept/approved.rs", has: "fences::may_claim(record.provenance, &manifest.api)", why: "Where it came from, told to the window, and needed to claim a block." },
  { file: "app/src-tauri/src/plugins/kept/sheets.rs", has: "official: record.is_official()", why: "Told to the window, which says whose sheet it is for any other." },
  { file: "app/src-tauri/src/plugins/kept/sheets.rs", has: "official: one.official", why: "Told to the window, which says whose sheet it is for any other." },
  { file: "app/src-tauri/src/plugins/kept/blocks.rs", has: "(!who.is_official()).then", why: "Trust: what any other writes in a document says who wrote it." },
  { file: "app/src/Quick.tsx", has: "!added.official", why: "Identity: the capture says whose mode it is and where it writes, unless it comes with Tisty." },
  { file: "app/src/Quick.tsx", has: "mode.official)", why: "Identity: the capture says whose mode it is and where it writes, unless it comes with Tisty." },
  { file: "app/src/Quick.tsx", has: "!chosen.official", why: "Identity: the capture says whose mode it is and where it writes, unless it comes with Tisty." },
  { file: "app/src/plugins/running/PluginWindow.tsx", has: "warningFor(kept?.row.official", why: "Trust: what comes with Tisty is asked about with no warning of a stranger." },
  { file: "app/src/plugins/running/PluginWindow.tsx", has: "back: kept?.row.official", why: "Removed, the installer's copy can be brought back." },
  { file: "app/src/plugins/running/PluginWindow.tsx", has: 'row.why === "unbacked" && !row.official', why: "Identity: says whether it is Tisty's own or where it came from." },
  { file: "app/src/plugins/running/PluginWindow.tsx", has: "FROM_WORD[row.provenance]", why: "Identity: says whether it is Tisty's own or where it came from." },
  { file: "app/src/plugins/kept/captures.ts", has: "typeof mode.official", why: "Whether a kept capture reads whole." },
  { file: "app/src/plugins/running/homes.ts", has: "one?.together === true", why: "One process for the frames of what comes with Tisty; any other gets its own." },
  { file: "app/src/plugins/kept/opened.ts", has: 'provenance === "reviewedToChangeTisty"', why: "Trust: who Tisty answers for, told by where it came from." },
  { file: "app/src/plugins/kept/keeping.ts", has: "if (official) return", why: "Identity: who made it, for what comes with Tisty by its account." },
  { file: "app/src/plugins/kept/keeping.ts", has: "row.official", why: "The installer's copy stands in for one of Tisty's own that failed." },
  { file: "app/src/ui/PluginExplorer.tsx", has: "<PluginMark official={entry.official}", why: "Identity: the mark of Tisty's own beside the name." },
  { file: "app/src/ui/PluginExplorer.tsx", has: "entries.some((one) => !one.official)", why: "Words: says that nobody else has published one yet, and offers to create the first." },
  { file: "app/src/ui/PluginFrom.tsx", has: 'provenance !== "reviewedToChangeTisty"', why: "Identity: any other is told by its id too." },
  { file: "app/src/ui/PluginInstall.tsx", has: "card.provenance", why: "Identity and trust: the mark, where it came from, and no stranger's warning for Tisty's own." },
  { file: "app/src/ui/PluginInstall.tsx", has: "warningFor(card.official", why: "Identity and trust: the mark, where it came from, and no stranger's warning for Tisty's own." },
  { file: "app/src/ui/PluginInstall.tsx", has: "!card.official", why: "Identity and trust: the mark, where it came from, and no stranger's warning for Tisty's own." },
  { file: "app/src/ui/PluginMark.tsx", has: "if (official)", why: "Identity: the mark of Tisty's own." },
  { file: "app/src/ui/PluginPermissions.tsx", has: "warningFor(row.official", why: "Trust: no stranger's warning for Tisty's own." },
  { file: "app/src/ui/PluginCards.tsx", has: 'row.provenance === "loose"', why: "Identity: where it came from, said of any other; a file, of any." },
  { file: "app/src/ui/PluginCards.tsx", has: "<PluginMark official", why: "Identity: the mark beside the name, on the cards of Tisty's own and on those of any other." },
  { file: "app/src/ui/Plugins.tsx", has: "besides", why: "Settings: what is said of a plugin goes under its own cards, Tisty's or the community's." },
  { file: "app/src-tauri/src/plugins/running/health.rs", has: "record.is_official()", why: "Settings: one of Tisty's own is installed or removed, never turned off." },
  { file: "crates/tisty-check-plugin/src/main.rs", has: "Provenance::ReviewedToChangeTisty", why: "The check of a package judges it as the reviewer it is told about would." },
  { file: "crates/tisty-cli/src/run_script.rs", has: "record.is_official() || community_said", why: "Community switch: a script approved for what comes with Tisty runs without it." },
  { file: "app/src-tauri/src/plugins/running/mirrors/crossing/hooks.rs", has: "record.is_official() || community_on", why: "Community switch: a hook goes over only to a script that whoever runs them would run." },
  { file: "crates/tisty-cli/src/mcp/workspace/plugin_guides.rs", has: "record.provenance", why: "A guide is framed for the agents with where it came from." },
  { file: "crates/tisty-plugin/src/backing.rs", has: ".provenance", why: "Trust: the seal must back what the record says of where it came from." },
  { file: "crates/tisty-plugin/src/backing.rs", has: "Provenance::ReviewedToChangeTisty", why: "Trust: the seal must back what the record says of where it came from." },
  { file: "crates/tisty-plugin/src/bundled.rs", has: "Provenance::ReviewedToChangeTisty", why: "The installer's package is admitted as reviewed to change Tisty." },
  { file: "crates/tisty-plugin/src/bundled.rs", has: "admission.provenance()", why: "The installer's package is admitted as reviewed to change Tisty." },
  { file: "crates/tisty-plugin/src/given.rs", has: "record.provenance == Provenance::Loose", why: "Trust: only one with no seal is lent what a reviewed one has, for who makes it to try." },
  { file: "crates/tisty-plugin/src/install.rs", has: "admission.provenance()", why: "The record keeps where it came from." },
  { file: "crates/tisty-plugin/src/keeping.rs", has: "one.official", why: "Choice: with nothing chosen, a kind goes to Tisty's own; the folder of the agents never to another unasked." },
  { file: "crates/tisty-plugin/src/keeping.rs", has: "official().or", why: "Choice: with nothing chosen, a kind goes to Tisty's own; the folder of the agents never to another unasked." },
  { file: "crates/tisty-plugin/src/keeping.rs", has: "one.is_official()", why: "Community switch: what comes with Tisty is offered without it." },
  { file: "crates/tisty-plugin/src/lib.rs", has: "self.provenance", why: "Trust: who is official, and the ids kept for them." },
  { file: "crates/tisty-plugin/src/lib.rs", has: "is_official(", why: "Trust: who is official, and the ids kept for them." },
  { file: "crates/tisty-plugin/src/lib.rs", has: "Provenance::ReviewedToChangeTisty", why: "Trust: who is official, and the ids kept for them." },
  { file: "crates/tisty-plugin/src/record.rs", has: "is_official(&self.id", why: "Trust: the same of the one installed, and what its review lets it be granted." },
  { file: "crates/tisty-plugin/src/record.rs", has: "judged.provenance", why: "Trust: the same of the one installed, and what its review lets it be granted." },
  { file: "crates/tisty-plugin/src/record.rs", has: "self.provenance", why: "Trust: the same of the one installed, and what its review lets it be granted." },
  { file: "crates/tisty-plugin/src/record.rs", has: "self.is_official() || community_on", why: "Community switch: what comes with Tisty runs without it." },
  { file: "crates/tisty-plugin/src/runs.rs", has: "provenance == Provenance::Loose", why: "Trust: only one with no seal is lent what a reviewed one has, for who makes it to try." },
  { file: "crates/tisty-plugin/src/trust.rs", has: "Provenance::ReviewedToChangeTisty", why: "Trust: what a review that may change Tisty makes of a package." },
  { file: "crates/tisty-plugin/src/update.rs", has: ".provenance", why: "Trust: an update may not come from a lesser review than what it replaces." },
  { file: "app/src/plugins/running/PluginFolder.tsx", has: "!official(plugin)", why: "Identity: says whose view it is, for any that is not Tisty's own." },
  { file: "app/src/plugins/running/PluginStage.tsx", has: "!official(shown.plugin)", why: "Identity: says whose view it is, for any that is not Tisty's own." },
  { file: "app/src/ui/Tree.tsx", has: "!official(brought.by.plugin)", why: "Identity: says whose folder it is, for any that is not Tisty's own." },
  { file: "app/src/ui/PluginSettings.tsx", has: "!official(plugin)", why: "Trust: warns that a stranger's plugin reads what is typed into its settings." },
  { file: "app/src/plugins/kept/keeping.ts", has: "!official && (asked.class", why: "Trust: no stranger's warning for Tisty's own." },
  { file: "app/src/plugins/running/updating.ts", has: 'provenance !== "loose"', why: "Trust: an update from a file is never applied unasked." },
  { file: "app/src/ui/PluginFrom.tsx", has: 'provenance === "loose"', why: "Identity: one from a file is said in amber." },
  { file: "app/src-tauri/src/plugins/kept/who.rs", has: "match provenance", why: "Where it came from, named for the window to say it." },
  { file: "crates/tisty-plugin/src/fences.rs", has: "provenance >= Provenance::Reviewed", why: "Trust: only a reviewed one may claim a block Tisty names." },
  { file: "app/src/commanding.ts", has: "official(plugin) ? title", why: "Identity: a command of any other says its plugin beside it." },
  { file: "app/src/plugins/kept/sheets.ts", has: "official(one)", why: "Choice: until it is known who keeps a folder, Tisty's own stand in." },
  { file: "crates/tisty-plugin/src/lib.rs", has: "came_with_tisty(", why: "Trust: who comes with Tisty, by its id and by who reviewed it." },
  { file: "crates/tisty-plugin/src/record.rs", has: "came_with_tisty(", why: "Trust: the same, of the one installed." },
  { file: "crates/tisty-plugin/src/bundled.rs", has: "came_with_tisty(", why: "The installer's package: lets in its own copy and no other." },
  { file: "crates/tisty-plugin/src/install.rs", has: "came_with_tisty(", why: "Trust: no terms are shown for what comes with Tisty." },
  { file: "crates/tisty-plugin/src/update.rs", has: "came_with_tisty(", why: "Trust: no terms for its updates, and its copy goes back with an older Tisty." },
  { file: "app/src-tauri/src/plugins/running/looking.rs", has: "came_with_tisty(", why: "Trust: no terms are shown for what comes with Tisty." },
  { file: "app/src-tauri/src/plugins/running/news.rs", has: "came_with_tisty(", why: "Trust: whose the installer's copy is, and no terms for its updates." },
  { file: "app/src-tauri/src/plugins/running/listing.rs", has: "came_with_tisty(", why: "Safe start: only what comes with Tisty opens after two starts that failed." },
  { file: "app/src-tauri/src/plugins/running/open.rs", has: "came_with_tisty(", why: "Safe start, and the process shared by what comes with Tisty." },
  { file: "crates/tisty-plugin/src/sheets.rs", has: "OF_TISTY.contains(", why: "The types diary and ideas are Tisty's own, and their names do not say who makes them, so it is told here." },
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
