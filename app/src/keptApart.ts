import { agentHead } from "./agentDocs";
import { valuesIn } from "./front";

const SKILL_FILE = /^[^/]+\/skill\/(?:.+\/)?SKILL\.md$/i;
const FENCED = /^---[ \t]*\r?\n([\s\S]*?\r?\n)?(?:---|\.\.\.)[ \t]*\r?\n/;
const NEEDED = [
  /^name[ \t]*:[ \t]*(?!(?:""|'')[ \t]*\r?$)\S/im,
  /^description[ \t]*:[ \t]*(?!(?:""|'')[ \t]*\r?$)\S/im,
];

// One that lacks its name or what it does stays among the words, where whoever writes them can mend it.
const skillHead = (words: string): string => {
  const found = FENCED.exec(words);
  return found && NEEDED.every((one) => one.test(found[1] ?? "")) ? found[0] : "";
};

/** The start of a document that its card tells, and so is not among the words under it. */
export const keptApart = (body: string): string => {
  const own = agentHead(body);
  const skill = own !== "" && SKILL_FILE.test(valuesIn(body, "agent")?.[0] ?? "");
  return skill ? own + skillHead(body.slice(own.length)) : own;
};
