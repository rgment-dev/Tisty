import type { Reference, RefKind } from "./core";
import { weigh } from "./format";
import { type Counted, fill, perCount, t, type Word } from "./locales";

const DRAWN: Record<RefKind, [figure: string, word: Word]> = {
  pr: ["pullrequest", "refKindPr"],
  issue: ["issue", "refKindIssue"],
  discussion: ["chat", "refKindDiscussion"],
  ticket: ["ticket", "refKindTicket"],
  commit: ["commit", "refKindCommit"],
  branch: ["branch", "refKindBranch"],
  worktree: ["folder-tree", "refKindWorktree"],
  session: ["terminal", "refKindSession"],
  run: ["play", "refKindRun"],
  release: ["tag", "refKindRelease"],
  design: ["design", "refKindDesign"],
  page: ["page", "refKindPage"],
  web: ["earth", "refKindWeb"],
  doc: ["doc", "refKindDoc"],
  task: ["checkbox", "refKindTask"],
  file: ["clip", "refKindFile"],
  other: ["link", "refKindOther"],
};

/** Offered at a glance; the rest wait behind «Other». */
export const COMMON: readonly RefKind[] = [
  "pr",
  "issue",
  "discussion",
  "ticket",
  "commit",
  "branch",
  "session",
  "design",
];

/** Found by their name, so nobody says what they are. */
export const OF_TISTY: readonly RefKind[] = ["doc", "task", "file"];

/** What Tisty holds has only its own name and address, so there is nothing to correct in it. */
export const isOfTisty = (one: Reference): boolean =>
  OF_TISTY.includes(one.kind) && !/^https?:/i.test(one.target ?? "");

export const kindFigure = (kind: RefKind): string => DRAWN[kind][0];

const COUNTED: Record<RefKind, Counted> = {
  pr: "refCountPr",
  issue: "refCountIssue",
  discussion: "refCountDiscussion",
  ticket: "refCountTicket",
  commit: "refCountCommit",
  branch: "refCountBranch",
  worktree: "refCountWorktree",
  session: "refCountSession",
  run: "refCountRun",
  release: "refCountRelease",
  design: "refCountDesign",
  page: "refCountPage",
  web: "refCountWeb",
  doc: "refCountDoc",
  task: "refCountTask",
  file: "refCountFile",
  other: "refCountOther",
};

export const kindCount = (kind: RefKind, count: number): string => perCount(COUNTED[kind], count);

export const kindWord = (kind: RefKind): string => t(DRAWN[kind][1]);

const SHORT_HASH = 7;
const TICKET_KEY = /[/=]([A-Z][A-Z0-9_]*-\d+)(?=[/?#&]|$)/;
const NUMBERED: readonly RefKind[] = ["pr", "issue", "discussion"];

const siteOf = (target: string | undefined): { host: string; path: string } | null => {
  try {
    const at = new URL(target ?? "");
    if (!/^https?:$/.test(at.protocol)) return null;
    return { host: at.host.replace(/^www\./, ""), path: at.pathname.replace(/\/$/, "") };
  } catch {
    return null;
  }
};

/** What is copied of it, and what names it when nobody gave it a title. */
export const wordsOf = (one: Reference): string =>
  one.target ?? one.session ?? one.commit ?? one.branch ?? one.title ?? "";

export const nameOf = (one: Reference): string => {
  if (one.title) return one.title;
  if (one.kind === "session") return kindWord("session");
  if (!one.target && one.commit) return one.commit.slice(0, SHORT_HASH);
  if (!one.target && one.branch) return one.branch;
  const site = siteOf(one.target);
  if (site) return `${site.host}${site.path}`;
  return wordsOf(one).split("/").pop() || kindWord(one.kind);
};

type Named = Readonly<Record<string, string>>;

const plainDetail = (one: Reference, agents: Named): string | undefined => {
  if (one.gone) return t("leftGone");
  if (one.away) return t("leftAway");
  if (one.kind === "session") return agents[one.agent ?? ""] ?? one.agent;
  if (one.kind === "file") return one.bytes === undefined ? undefined : weigh(one.bytes);
  const number = NUMBERED.includes(one.kind) && /\/(\d+)(?:[/?#]|$)/.exec(one.target ?? "")?.[1];
  if (number) return `#${number}`;
  const key = one.kind === "ticket" && TICKET_KEY.exec(one.target ?? "")?.[1];
  if (key) return key;
  if (one.commit) return one.commit.slice(0, SHORT_HASH);
  return one.repo?.split("/").pop() ?? siteOf(one.target)?.host;
};

/** The few words beside its name, and none that the name already says. */
export const detailOf = (one: Reference, agents: Named, step?: number | null): string => {
  const name = nameOf(one);
  const said = [plainDetail(one, agents), one.elsewhere].filter(
    (word) => word && !name.includes(word),
  );
  if (step) said.push(fill("layerStepN", String(step)));
  return said.join(" · ");
};
