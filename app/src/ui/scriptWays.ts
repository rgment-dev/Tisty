import type { ScriptLine, ScriptRow } from "../api/pluginScripts";
import { fill, t, type Word } from "../locales";
import { plainToSee } from "./unseen";

export const shownLines = (text: string) => text.split("\n").map(plainToSee).join("\n");

const textsOf = ({ output, errors }: ScriptRow) =>
  [output, errors].flatMap((said) =>
    typeof said === "string" ? [] : [said.text.text, said.text.silent],
  );

const rowsOf = (lines: readonly ScriptLine[]) =>
  lines.flatMap(({ answers }) => answers.flatMap(({ rows }) => rows ?? []));

// One held back by its round ends with 0 and says nothing.
const otherCode = ({ on, code, repeat }: ScriptRow) =>
  repeat !== undefined || (code !== undefined && (typeof on === "string" || code !== on.code));

const quiets = ({ output, errors, repeat }: ScriptRow) =>
  repeat !== undefined || output === "nothing" || errors === "nothing";

// Said neither in words nor by its code, the caller takes it for well done.
const hushes = (row: ScriptRow) =>
  (row.on === "late" || row.on === "not-run") &&
  (!row.code || textsOf(row).every((text) => text === ""));

const namesOf = ({ answers, about = "" }: ScriptLine) => [
  about,
  ...answers.flatMap(({ when = [], rows }) => [
    ...when.map(({ of }) => ("field" in of ? of.field : of.var)),
    ...(rows ?? []).flatMap(({ repeat }) => (repeat ? [...repeat.by, repeat.told ?? ""] : [])),
  ]),
];

/** What the ways to call a script may do that the script itself does not show, in one line. */
export function inShort(lines: readonly ScriptLine[]): string {
  const rows = rowsOf(lines);
  const skips = lines.some(({ answers }) => answers.some((table) => table.rows === null));
  const facts: [boolean, Word][] = [
    [skips, "pluginScriptMaySkip"],
    [rows.some(({ stops }) => stops === true), "pluginScriptMayStop"],
    [rows.some((row) => textsOf(row).some((text) => text !== "")), "pluginScriptMaySay"],
    [rows.some(otherCode), "pluginScriptMayCode"],
    [rows.some(quiets), "pluginScriptMayQuiet"],
    [rows.some(hushes), "pluginScriptMayHush"],
    [lines.some(({ vars }) => Object.keys(vars).length > 0), "pluginScriptMayVars"],
    [lines.some(({ about }) => about !== undefined), "pluginScriptMayAbout"],
  ];
  const said = facts.filter(([holds]) => holds).map(([, word]) => t(word));
  const many =
    lines.length === 1 ? t("pluginScriptWay") : fill("pluginScriptWays", String(lines.length));
  return [many, ...(said.length > 0 ? said : [t("pluginScriptPlain")])].join(" · ");
}

/** Whether something in them would not be seen as it is. */
export const hides = (lines: readonly ScriptLine[]) =>
  rowsOf(lines)
    .flatMap(textsOf)
    .some((text) => shownLines(text) !== text) ||
  lines
    .flatMap((line) => [...Object.entries(line.vars).flat(), ...namesOf(line)])
    .some((text) => plainToSee(text) !== text);
