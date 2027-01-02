import type { PluginTone, TreeAdd, TreeNote, TreeRow } from "tisty-api";
import type { AgentRow } from "../agentsSync";
import type { Filed, Folded, Papers } from "../api/documents";
import type { Apart } from "../api/pluginTrees";
import { below } from "../folders";
import { t, type Word } from "../locales";
import { mayAdd } from "../plugins/calls/interface/treeAdding";
import { AGENTS_AT, type FolderPlace } from "../plugins/kept/stands";
import type { TreeShown } from "../plugins/kept/trees";
import type { SkillGroup } from "./agentRows";

export interface LaidAdd {
  readonly title: string;
  readonly command: string;
  readonly choices: NonNullable<TreeAdd["choices"]>;
}

export type LaidRow =
  | {
      readonly is: "section";
      readonly id: string;
      readonly title: string;
      readonly icon?: string;
      readonly add?: LaidAdd;
      readonly rows: readonly LaidRow[];
    }
  | { readonly is: "folder"; readonly folder: Folded; readonly rows: readonly LaidRow[] }
  | {
      readonly is: "name";
      readonly key: string;
      readonly name: string;
      readonly note?: string;
      readonly rows: readonly LaidRow[];
    }
  | { readonly is: "skill"; readonly skill: SkillGroup }
  | { readonly is: "doc"; readonly doc: Filed }
  /** What is past the most that show at once, drawn when the person asks for it. */
  | { readonly is: "more"; readonly key: string; readonly rows: readonly LaidRow[] }
  | {
      readonly is: "action";
      readonly id: string;
      readonly title: string;
      readonly command: string;
      readonly dot?: { readonly tone: PluginTone; readonly said: string };
      readonly note?: string;
    };

/** What a plugin says of a document beside its name, in the words of its manifest or, once unsure, in Tisty's. */
export interface DocSaid {
  readonly dot?: { readonly tone: PluginTone; readonly said: string };
  readonly note?: string;
  readonly icon?: string;
}

export interface Laid {
  readonly rows: readonly LaidRow[];
  readonly said: ReadonlyMap<string, DocSaid>;
  /** Every document a row names, so it is not drawn again where it is kept. */
  readonly placed: ReadonlySet<string>;
  /** Those drawn away from their own folder, where nothing can be dropped beside them. */
  readonly apart: ReadonlySet<string>;
  /** Folders with a row of their own, or with every document drawn elsewhere. */
  readonly folders: ReadonlySet<string>;
}

const MOST_AT_ONCE = 100;
const WHY_APART: Record<Apart, Word> = {
  unread: "pluginTreeUnread",
  strange: "pluginTreeStrange",
  full: "pluginTreeFull",
};

/** Past the most that show at once, the rest waits behind a row that says how many it is. */
const cutAt = (rows: readonly LaidRow[], key: string): readonly LaidRow[] => {
  const many = rows.filter((one) => one.is === "doc" || one.is === "name" || one.is === "skill");
  if (many.length <= MOST_AT_ONCE) return rows;
  const rest = new Set<LaidRow>(many.slice(MOST_AT_ONCE));
  return [
    ...rows.filter((one) => !rest.has(one)),
    { is: "more", key: `more:${key}`, rows: [...rest] },
  ];
};

/** The keys of the rows a document waits behind, or nothing when none of these rows is it. */
export function waitsBehind(rows: readonly LaidRow[], id: string): readonly string[] | undefined {
  for (const row of rows) {
    if (row.is === "doc" && row.doc.id === id) return [];
    if (row.is === "skill" && row.skill.docs.some((one) => one.id === id)) return [];
    if (!("rows" in row)) continue;
    const inner = waitsBehind(row.rows, id);
    if (inner) return row.is === "more" ? [row.key, ...inner] : inner;
  }
  return undefined;
}

const skillKey = (doc: Filed, row: AgentRow | undefined): string | undefined =>
  row?.skill ? `skill:${doc.folder ?? ""}:${row.level}:${row.skill}` : undefined;

function skillOver(
  name: string,
  note: string | undefined,
  rows: readonly LaidRow[],
  agentRows: ReadonlyMap<string, AgentRow>,
): SkillGroup | undefined {
  const docs = rows.flatMap((one) => (one.is === "doc" ? [one.doc] : []));
  const keys = new Set(docs.map((doc) => skillKey(doc, agentRows.get(doc.file))));
  const [key] = keys;
  return docs.length === rows.length && keys.size === 1 && key
    ? { key, label: name, docs, note }
    : undefined;
}

/** Turns what a plugin said into rows over the documents and folders drawn now. */
export function layRows(
  shown: TreeShown,
  { docs, folders }: Papers,
  agentRows: ReadonlyMap<string, AgentRow>,
  root: string,
): Laid {
  const { tree, unsure, asks, apart: after } = shown;
  const byFile = new Map(
    docs.filter((one) => !one.away && !one.pageOf).map((one) => [one.file, one]),
  );
  const byId = new Map(folders.filter((one) => !one.away).map((one) => [one.id, one]));
  const said = new Map<string, DocSaid>();
  const placed = new Set<string>();
  const apart = new Set<string>();
  const own = new Set<string>();
  const names = new Map<string, number>();
  const canAdd = mayAdd(shown);

  const add = (one: TreeAdd | undefined): LaidAdd | undefined => {
    const action = canAdd && one && tree.actions?.find((it) => it.id === one.action);
    return action
      ? { title: action.title, command: action.command, choices: one.choices ?? [] }
      : undefined;
  };

  const noted = (note: TreeNote | undefined) =>
    tree.notes?.find((one) => one.id === note?.id)?.title.replace("{name}", () => note?.name ?? "");

  const cut = (rows: readonly LaidRow[], key: string) => (asks ? cutAt(rows, key) : rows);

  const lay = (rows: readonly TreeRow[], folder: string): LaidRow[] =>
    rows.flatMap((row): LaidRow[] => {
      if (row.kind === "doc") {
        const doc = byFile.get(row.id);
        if (!doc || placed.has(doc.id)) return [];
        placed.add(doc.id);
        if (doc.folder !== folder) apart.add(doc.id);
        const state = tree.states?.find((one) => one.id === row.state);
        said.set(doc.id, {
          dot:
            state &&
            (unsure.has(doc.file)
              ? { tone: "off", said: t("pluginTreeUnsure") }
              : { tone: state.tone, said: state.title }),
          note: noted(row.note),
          icon: row.icon,
        });
        return [{ is: "doc", doc }];
      }
      if (row.kind === "action") {
        const action = canAdd && tree.actions?.find((one) => one.id === row.id);
        if (!action) return [];
        const state = tree.states?.find((one) => one.id === row.state);
        return [
          {
            is: "action",
            id: row.id,
            title: action.title,
            command: action.command,
            dot: state && { tone: state.tone, said: state.title },
            note: noted(row.note),
          },
        ];
      }
      if (row.kind === "folder") {
        const at = byId.get(row.id);
        if (!at || at.id === root || own.has(at.id)) return [];
        own.add(at.id);
        return [{ is: "folder", folder: at, rows: cut(lay(row.rows, at.id), at.id) }];
      }
      const inside = lay(row.rows ?? [], folder);
      if (row.kind === "group") {
        const skill = skillOver(row.name, noted(row.note), inside, agentRows);
        if (skill && skill.docs.length > 1) return [{ is: "skill", skill }];
        if (skill) {
          const [{ id }] = skill.docs;
          const words = said.get(id);
          if (words) said.set(id, { ...words, note: words.note ?? skill.note });
          return inside;
        }
        if (inside.length === 0) return [];
        const nth = (names.get(row.name) ?? 0) + 1;
        names.set(row.name, nth);
        return [
          {
            is: "name",
            key: `name:${row.name}:${nth}`,
            name: row.name,
            note: noted(row.note),
            rows: cut(inside, `${folder}:${row.name}:${nth}`),
          },
        ];
      }
      const section = tree.sections?.find((one) => one.id === row.id);
      const plus = add(row.add);
      if (!section || (inside.length === 0 && !plus)) return [];
      return [
        {
          is: "section",
          id: section.id,
          title: section.title,
          icon: section.icon,
          add: plus,
          rows: cut(inside, `${folder}:${section.id}`),
        },
      ];
    });

  const rows = cut(lay(shown.rows, root), root);
  for (const [file, why] of after) {
    const doc = byFile.get(file);
    if (doc && !placed.has(doc.id))
      said.set(doc.id, { dot: { tone: "off", said: t(WHY_APART[why]) } });
  }
  const under = below(folders, root);
  const drawn = new Set(own);
  for (const at of own) for (const one of below(folders, at)) drawn.add(one);
  const emptied = [...under].filter((id) => {
    if (id === root || drawn.has(id)) return false;
    const inside = below(folders, id);
    const held = docs.filter(
      (one) => !one.away && !one.pageOf && one.folder && inside.has(one.folder),
    );
    return (
      held.length > 0 && held.every((one) => placed.has(one.id) || drawn.has(one.folder ?? ""))
    );
  });
  return { rows, said, placed, apart, folders: new Set([...own, ...emptied]) };
}

/** The rows drawn in a folder, and what each may do, which goes by whoever said them. */
export interface Put {
  readonly by: TreeShown;
  readonly rows: readonly LaidRow[];
}

export interface LaidOver extends Omit<Laid, "rows"> {
  /** Those of each folder a plugin shows, by the id of the folder. */
  readonly rows: ReadonlyMap<string, Put>;
}

const NO_AGENTS: ReadonlyMap<string, AgentRow> = new Map();

/** What every plugin put, together: a document goes with one folder alone, so no two of them speak of it. */
export function laidOver(
  trees: ReadonlyMap<FolderPlace, TreeShown>,
  papers: Papers,
  agentRows: ReadonlyMap<string, AgentRow>,
  root: string | null | undefined,
): LaidOver {
  const rows = new Map<string, Put>();
  const said = new Map<string, DocSaid>();
  const [placed, apart, folders] = [new Set<string>(), new Set<string>(), new Set<string>()];
  for (const [place, by] of trees) {
    const ofAgents = place === AGENTS_AT;
    const at = ofAgents ? root : place;
    if (!at || !papers.folders.some((one) => one.id === at && !one.away)) continue;
    const laid = layRows(by, papers, ofAgents ? agentRows : NO_AGENTS, at);
    rows.set(at, { by, rows: laid.rows });
    for (const [doc, words] of laid.said) said.set(doc, words);
    for (const one of laid.placed) placed.add(one);
    for (const one of laid.apart) apart.add(one);
    for (const one of laid.folders) folders.add(one);
  }
  return { rows, said, placed, apart, folders };
}
