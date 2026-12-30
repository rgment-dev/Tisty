import type { HTMLAttributes, ReactNode } from "react";
import type { Filed, Folded } from "../api/documents";
import { fill } from "../locales";
import { AddMenu, AgentHeading, type RowOf } from "./AgentGroupRows";
import type { SkillGroup } from "./agentRows";
import RowDot from "./RowDot";
import TreeSection, { type Sections, sectionKey } from "./TreeSection";
import type { LaidAdd, LaidRow } from "./treeLaying";

export interface TreeDraw {
  step: number;
  rowOf: RowOf;
  sections: Sections;
  /// What waits behind a row that says how many it is, by its key.
  more: { open: (key: string) => boolean; show: (key: string) => void };
  paper: (doc: Filed, depth: number) => ReactNode;
  skill: (group: SkillGroup, depth: number) => ReactNode;
  branch: (folder: Folded, depth: number, rows: readonly LaidRow[]) => ReactNode;
  /// What makes a section take what is dropped on it, as its folder does.
  dropOf: (folder: string, section: string) => HTMLAttributes<HTMLDivElement>;
  onAdd: (add: Pick<LaidAdd, "command">, choice?: string) => void;
}

interface Props {
  rows: readonly LaidRow[];
  folder: string;
  /// What tells apart two sections of one name in one folder.
  scope?: string;
  depth: number;
  draw: TreeDraw;
}

function PlusOf({ add, at, draw }: Readonly<{ add: LaidAdd; at: string; draw: TreeDraw }>) {
  const { title, choices } = add;
  const only = choices.length === 1 ? choices[0].name : undefined;
  return (
    <AddMenu
      label={only ? `${title} · ${only}` : title}
      rowKey={`${at}:new`}
      rowOf={draw.rowOf}
      onAdd={() => draw.onAdd(add)}
      choices={choices.map(({ name, value }) => ({
        key: value,
        label: name,
        onPick: () => draw.onAdd(add, value),
      }))}
    />
  );
}

function Section({
  row,
  ...at
}: Readonly<Omit<Props, "rows"> & { row: Extract<LaidRow, { is: "section" }> }>) {
  const { folder, scope = folder, depth, draw } = at;
  const id = sectionKey(scope, `plugin:${row.id}`);
  // The title already sits a column in, past its chevron: one level alone would leave its rows beside it.
  const inner = { folder, scope: `${scope}/${row.id}`, depth: depth + 2, draw };
  return (
    <TreeSection
      id={id}
      named={row.title}
      icon={row.icon}
      depth={depth}
      step={draw.step}
      rowOf={draw.rowOf}
      sections={draw.sections}
      drop={draw.dropOf(folder, id)}
      add={row.add && <PlusOf add={row.add} at={id} draw={draw} />}
    >
      <PluginTreeRows {...inner} rows={row.rows} />
    </TreeSection>
  );
}

function ActionRow({
  row,
  at,
  depth,
  draw,
}: Readonly<{
  row: Extract<LaidRow, { is: "action" }>;
  at: string;
  depth: number;
  draw: TreeDraw;
}>) {
  return (
    <li>
      <div className="flex items-center rounded-md">
        <button
          type="button"
          {...draw.rowOf(at)}
          onClick={() => draw.onAdd(row)}
          className="flex min-w-0 flex-1 items-center gap-1.5 rounded-md py-1 pr-2 text-left text-[13px] text-soft hover:bg-hover"
          style={{ paddingLeft: `${8 + depth * draw.step + 24}px` }}
        >
          <span className="truncate">{row.title}</span>
          {row.note && (
            <span className="ml-auto shrink-0 pl-2 text-[11.5px] text-faint">{row.note}</span>
          )}
        </button>
        {row.dot && <RowDot {...row.dot} />}
      </div>
    </li>
  );
}

function MoreRow({
  many,
  at,
  depth,
  draw,
}: Readonly<{ many: number; at: string; depth: number; draw: TreeDraw }>) {
  return (
    <li>
      <button
        type="button"
        {...draw.rowOf(at)}
        onClick={() => draw.more.show(at)}
        className="flex w-full items-center rounded-md py-1 pr-2 text-left text-[13px] text-faint hover:bg-hover hover:text-soft"
        style={{ paddingLeft: `${8 + depth * draw.step + 24}px` }}
      >
        {fill("moreHere", String(many))}
      </button>
    </li>
  );
}

/// The rows a plugin put in a folder of Tisty's own, each drawn with the piece Tisty draws its own with.
export default function PluginTreeRows({
  rows,
  folder,
  scope = folder,
  depth,
  draw,
}: Readonly<Props>) {
  const { step } = draw;
  return rows.map((row) => {
    if (row.is === "doc") return draw.paper(row.doc, depth);
    if (row.is === "skill") return draw.skill(row.skill, depth);
    if (row.is === "folder") return draw.branch(row.folder, depth, row.rows);
    if (row.is === "action") {
      const at = `${scope}:action:${row.id}`;
      return <ActionRow key={at} row={row} at={at} depth={depth} draw={draw} />;
    }
    if (row.is === "more")
      return draw.more.open(row.key) ? (
        <PluginTreeRows
          key={row.key}
          rows={row.rows}
          folder={folder}
          scope={`${scope}/${row.key}`}
          depth={depth}
          draw={draw}
        />
      ) : (
        <MoreRow key={row.key} many={row.rows.length} at={row.key} depth={depth} draw={draw} />
      );
    if (row.is === "section")
      return (
        <Section key={row.id} row={row} folder={folder} scope={scope} depth={depth} draw={draw} />
      );
    return (
      <li key={row.key}>
        <ul>
          <AgentHeading named={row.name} note={row.note} depth={depth} step={step} />
          <PluginTreeRows
            rows={row.rows}
            folder={folder}
            scope={`${scope}/${row.key}`}
            depth={depth + 1}
            draw={draw}
          />
        </ul>
      </li>
    );
  });
}
