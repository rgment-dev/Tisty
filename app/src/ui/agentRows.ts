import { useEffect, useMemo, useRef, useState } from "react";
import { type AgentRow, agentsPrint, agentsRows, agentsTree } from "../agentsSync";
import type { Filed, Papers } from "../api/documents";
import { skillDirs, skillOf } from "../skillFolders";

const SKILL_FILE = "skill.md";

export interface SkillGroup {
  readonly key: string;
  readonly label: string;
  readonly docs: readonly Filed[];
  /// What the plugin that drew it says at its right.
  readonly note?: string;
}

export type Drawn = { readonly doc: Filed } | { readonly skill: SkillGroup };

export const inSkill = (row: AgentRow): string =>
  row.skill && row.name.startsWith(`${row.skill}/`)
    ? row.name.slice(row.skill.length + 1)
    : row.name;

export const NO_ROWS: ReadonlyMap<string, AgentRow> = new Map();
/** How long the folder waits to know what its files are: past it they are drawn as they stand. */
const LONGEST_WAIT_MS = 800;

/** What stands until the first answer comes: with it, which documents are one skill is not known yet. */
export const UNREAD_ROWS: ReadonlyMap<string, AgentRow> = new Map();

/// A skill inside a category folder belongs to the folder of its SKILL.md, not to the category.
export const nested = (rows: ReadonlyMap<string, AgentRow>): ReadonlyMap<string, AgentRow> => {
  const skills = [...rows.values()].filter((row) => row.skill !== null);
  const dirsOf = new Map<string, string[]>();
  for (const level of new Set(skills.map((row) => row.level)))
    dirsOf.set(
      level,
      skillDirs(skills.filter((row) => row.level === level).map((row) => row.name)),
    );
  const placed = new Map(rows);
  for (const [file, row] of rows) {
    if (row.skill === null) continue;
    const skill = skillOf(row.name, dirsOf.get(row.level) ?? []);
    if (skill === row.skill) continue;
    const own = row.name.toLowerCase() === `${skill}/${SKILL_FILE}`.toLowerCase();
    const label = own && row.label === row.skill ? (skill.split("/").pop() ?? skill) : row.label;
    placed.set(file, { ...row, skill, label });
  }
  return placed;
};

const versionOf = (one: Filed) => `${one.wrote ?? ""}:${one.bytes ?? ""}:${one.folder ?? ""}`;

const underAgents = (papers: Papers): ReadonlyMap<string, string> => {
  const tree = agentsTree(papers.folders);
  return new Map(
    papers.docs
      .filter((one) => one.folder && tree.has(one.folder))
      .map((one) => [one.file, versionOf(one)]),
  );
};

// Only the documents under AGENTS that changed are read again, so a person without AGENTS pays nothing.
export function useAgentRows(papers: Papers): ReadonlyMap<string, AgentRow> {
  const print = useMemo(() => agentsPrint(papers.docs, papers.folders), [papers]);
  const here = useMemo(() => underAgents(papers), [papers]);
  const hereNow = useRef(here);
  hereNow.current = here;
  const asked = useRef(new Map<string, string>());
  const [held, setHeld] = useState<ReadonlyMap<string, AgentRow>>(UNREAD_ROWS);
  // Nothing to read in it: its first document must not close what is already open.
  const bare = useMemo(() => !print && agentsTree(papers.folders).size > 0, [print, papers]);
  useEffect(() => {
    if (bare) setHeld((was) => (was === UNREAD_ROWS ? NO_ROWS : was));
  }, [bare]);
  const waits = held === UNREAD_ROWS && print !== "";
  useEffect(() => {
    if (!waits) return;
    const late = setTimeout(
      () => setHeld((was) => (was === UNREAD_ROWS ? NO_ROWS : was)),
      LONGEST_WAIT_MS,
    );
    return () => clearTimeout(late);
  }, [waits]);
  useEffect(() => {
    if (!print) return;
    const now = hereNow.current;
    const changed = [...now].filter(([file, version]) => asked.current.get(file) !== version);
    if (changed.length === 0) return;
    let gone = false;
    agentsRows(changed.map(([file]) => file))
      .then((answer) => {
        if (gone) return;
        for (const [file, version] of changed) asked.current.set(file, version);
        setHeld((was) => {
          const next = new Map(was);
          for (const [file] of changed) next.delete(file);
          for (const one of answer) next.set(one.file, one);
          return next;
        });
      })
      .catch(() => {
        if (!gone) setHeld((was) => (was === UNREAD_ROWS ? NO_ROWS : was));
      });
    return () => {
      gone = true;
    };
  }, [print]);
  return useMemo(() => {
    if (here.size === 0) return NO_ROWS;
    if (held === UNREAD_ROWS) return held;
    return nested(new Map([...held].filter(([file]) => here.has(file))));
  }, [held, here]);
}
