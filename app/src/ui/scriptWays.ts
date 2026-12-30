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

// One held back by its round ends with 0, and so does one that never ran unless its row says another.
function otherCode({ on, code, repeat }: ScriptRow): boolean {
  if (repeat) return true;
  if (typeof on !== "string") return code !== undefined && code !== on.code;
  return on !== "any-other" || code !== undefined;
}

const quiets = ({ on, output, errors }: ScriptRow) =>
  on !== "not-run" && (output === "nothing" || errors === "nothing");

/** What the ways to call a script may do that the script itself does not show, in one line. */
export function inShort(lines: readonly ScriptLine[]): string {
  const rows = rowsOf(lines);
  const skips = lines.some(({ answers }) => answers.some((table) => table.rows === null));
  const facts: [boolean, Word][] = [
    [skips, "pluginScriptMaySkip"],
    [rows.some((row) => textsOf(row).some((text) => text !== "")), "pluginScriptMaySay"],
    [rows.some(otherCode), "pluginScriptMayCode"],
    [rows.some(quiets), "pluginScriptMayQuiet"],
    [lines.some(({ vars }) => Object.keys(vars).length > 0), "pluginScriptMayVars"],
  ];
  const said = facts.filter(([holds]) => holds).map(([, word]) => t(word));
  const many =
    lines.length === 1 ? t("pluginScriptWay") : fill("pluginScriptWays", String(lines.length));
  return [many, ...(said.length > 0 ? said : [t("pluginScriptPlain")])].join(" · ");
}

/** Whether something in them would not be seen as it is. */
export const hides = (lines: readonly ScriptLine[]) =>
  [
    ...lines.flatMap(({ name, vars }) => [name, ...Object.entries(vars).flat()]),
    ...rowsOf(lines).flatMap(textsOf),
  ].some((text) => shownLines(text) !== text);
