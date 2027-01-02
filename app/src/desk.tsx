import { createContext, use, useContext, useLayoutEffect, useRef, useState } from "react";
import type { PluginDocOption, PluginView } from "tisty-api";
import { agentsNamed, agentsRoot, folderShown, inAgents } from "./agentsSync";
import { pluginConfigure } from "./api/pluginKeeping";
import { pluginSheetBegun } from "./api/pluginSheets";
import { brainstormBegun } from "./brainstorm";
import type { Filed, Folded, List, Snapshot, Task } from "./core";
import { detailOf, erasing } from "./detailing";
import { diaryToday } from "./diary";
import {
  docChoices,
  folderChoices,
  type Hands,
  hereChoices,
  type OfAgents,
  stageFor,
} from "./docMenus";
import { focusTo } from "./focusing";
import { AGENTS, hideChoice, pluginViewKey, rowKey } from "./hiding";
import { askHistory } from "./historyAsked";
import { layoutOf } from "./layout";
import { type ListHands, listChoices } from "./listMenus";
import { t } from "./locales";
import { docPlace, placeOf } from "./places";
import { hiddenIn } from "./plugins/calls/interface/around";
import {
  dropWaiting,
  sheetChoices,
  viewChoices,
  withBars,
} from "./plugins/calls/interface/pluginChoices";
import { mainsOf } from "./plugins/calls/interface/typed";
import type { FolderPlace } from "./plugins/kept/folders";
import { withFolderHere } from "./plugins/kept/folderWays";
import { type Shown, viewNames } from "./plugins/kept/offered";
import { rowsNow, type TypeRow } from "./plugins/kept/rows";
import { AGENTS_AT } from "./plugins/kept/stands";
import { saidPlainly } from "./refusal";
import { taskChoices } from "./taskMenus";
import type { Choice } from "./ui/Menu";
import type { Chosen } from "./views";
import type { Companion, Mode, useWindow } from "./windowing";

type State = ReturnType<typeof useWindow>;

const NOTHING: Task[] = [];
const NONE = {};
const joins = new WeakMap<object, WeakMap<object, object>>();

// The same pair of answers gives back the same map, so what the list keeps from it holds.
const joined = <T extends object>(found: T | undefined, held: T | undefined): T => {
  const first = found ?? NONE;
  const then = held ?? NONE;
  let after = joins.get(first);
  if (!after) {
    after = new WeakMap();
    joins.set(first, after);
  }
  let both = after.get(then);
  if (!both) {
    both = { ...found, ...held };
    after.set(then, both);
  }
  return both as T;
};

export function deskOf(state: State, data: Snapshot) {
  const {
    tight,
    cramped,
    side,
    upcomingHidden,
    say,
    error,
    setError,
    selected,
    setSelected,
    setReturning,
    mode,
    setMode,
    chosen,
    setChosen,
    setQuery,
    setCameFrom,
    found,
    setFound,
    setMakingFolder,
    setMakingDiagram,
    setRenaming,
    setEditingList,
    docRoom,
    setCompanion,
    noted,
    afootNow,
    setMenu,
    carries,
    papers,
    board,
    papersChanged,
    newDoc,
    bringIn,
    dropFolder,
    dropDoc,
    bringBack,
    openDoc,
    hangIt,
    showing,
    setHere,
    held,
    show,
    waiting,
    greet,
    leaving,
    torn,
    asked,
    parcels,
    asking,
    marking,
    load,
    tasksChanged,
    act,
    dropping,
  } = state;
  const task = held?.id === selected ? held : undefined;
  // While the whole task is asked for, the room for it stays, so the list does not jump.
  const open = task !== undefined || waiting;

  const wanted = chosen.tags ?? [];
  const taggedDocs = wanted.length
    ? papers.docs.filter(
        (one) => !one.away && wanted.every((tag) => (one.tags ?? []).includes(tag)),
      )
    : [];

  const laid = layoutOf({
    chosen,
    open,
    mode,
    tight,
    cramped,
    docRoom,
    side,
    hidden: upcomingHidden,
    calm:
      !asking && !greet && !leaving && !torn && !asked && !afootNow && !error && !parcels.asking,
  });

  const remember = (next: Mode) => {
    try {
      localStorage.setItem("detail", next);
    } catch {}
    setMode(next);
  };

  const wipe = (task: Task) =>
    erasing(task, {
      clear: () => setError(null),
      gone: () => {
        setSelected(undefined);
        setFound(null);
        say(t("erased"));
        load();
        carries.current?.changed();
      },
      fail: (e) => setError(saidPlainly(e)),
    });

  const hands: Hands = {
    papers,
    showing,
    newDoc,
    newFrom: (create, folder) => setMakingDiagram({ into: folder, create }),
    bringIn,
    makeFolderIn: (folder) => setMakingFolder({ into: folder ?? null }),
    rename: setRenaming,
    parcels,
    changed: papersChanged,
    fail: (e) => setError(saidPlainly(e)),
    failWith: setError,
    noted: (text) => noted(text),
    open: (doc) => setChosen({ named: "docs", doc }),
    history: (doc) => {
      askHistory(doc);
      setChosen({ named: "docs", doc });
    },
    dropFolder,
    dropDoc,
    bringBack,
    hangIt,
  };

  const hereMenu = (at: { x: number; y: number }) =>
    setMenu({ at, label: t("docsActions"), choices: hereChoices(hands) });

  const folderMenu = (folder: Folded, at: { x: number; y: number }) =>
    stageFor(folder, papers, (stage, agents) =>
      withFolderHere(folder.id, (shown) =>
        withBars(
          "folder",
          folder.id,
          { folder: folder.id },
          hands.failWith,
          (theirs) =>
            setMenu({
              at,
              on: folder.id,
              label: t("folderActions"),
              choices: [...folderChoices(folder, hands, stage, shown), ...theirs],
            }),
          agents,
          folderShown(folder, papers.folders),
        ),
      ),
    );

  // Agents with nothing brought yet has no folder, so its row's menu offers only to hide it.
  const agentsMenu = (at: { x: number; y: number }) =>
    setMenu({
      at,
      on: AGENTS,
      label: agentsNamed(),
      choices: [{ ...hideChoice(AGENTS), apart: false }],
    });

  const rowMenu = (row: TypeRow, at: { x: number; y: number }) => {
    const today: Choice[] =
      row.kind === "diary"
        ? [{ key: "today", icon: "♡", label: t("diaryOpenToday"), onPick: () => void toRow(row) }]
        : [];
    const own = [...today, ...sheetChoices(row.kind, setError)];
    const key = rowKey(row.kind);
    setMenu({
      at,
      on: key,
      label: row.title,
      choices: [...own, { ...hideChoice(key), apart: own.length > 0 }],
    });
  };

  const pluginViewMenu = (shown: Shown<PluginView>, at: { x: number; y: number }) => {
    const { plugin, item } = shown;
    setMenu({
      at,
      on: pluginViewKey(plugin.id, item.id),
      label: viewNames(shown).join(" · "),
      choices: [
        {
          key: "configure",
          icon: "⚙",
          label: t("pluginConfigure"),
          onPick: () =>
            void pluginConfigure(plugin.id).catch((problem) => setError(saidPlainly(problem))),
        },
        hideChoice(pluginViewKey(plugin.id, item.id)),
        ...viewChoices(plugin.id, item.id, setError),
      ],
    });
  };

  const docMenu = (doc: Filed, at: { x: number; y: number }, first: Choice[] = []) => {
    const ofAgents = placeOf(doc, papers) === "agents";
    const hides = hiddenIn(doc.file, ofAgents);
    const asks = agentsRoot(papers.folders) !== undefined;
    if (!asks && !(hides instanceof Promise)) return docMenuOf(doc, at, first, {}, hides);
    const last = dropWaiting();
    const told: Promise<OfAgents> = asks
      ? docPlace(doc.file).then(
          ({ cards, agentsFile }) => ({ common: ofAgents && cards, file: agentsFile }),
          () => ({}),
        )
      : Promise.resolve({});
    void Promise.all([told, hides]).then((said) => {
      if (last()) docMenuOf(doc, at, first, ...said);
    });
  };

  const mainsNow = () => mainsOf(papers.docs, rowsNow(), board);

  // The document its row opens is drawn as the row, so its menu is the row's too, with what deletes it last.
  const withRow = (plain: Choice[], { kind }: TypeRow): Choice[] => {
    const key = rowKey(kind);
    const kept = plain.filter((one) => one.key !== "drop" && one.key !== "hide");
    return [
      ...kept,
      ...sheetChoices(kind, setError).map((one, at) => (at ? one : { ...one, apart: true })),
      hideChoice(key),
      ...plain.filter((one) => one.key === "drop"),
    ];
  };

  const docMenuOf = (
    doc: Filed,
    at: { x: number; y: number },
    first: Choice[],
    ofAgents: OfAgents,
    hides: readonly PluginDocOption[],
  ) =>
    withBars("doc", doc.file, { doc: doc.file }, hands.failWith, (theirs) => {
      const plain = docChoices(doc, hands, doc.file === board, ofAgents, hides);
      const row = rowsNow().find(({ kind }) => mainsNow().get(kind) === doc.file);
      const own = [...(row ? withRow(plain, row) : plain), ...theirs];
      setMenu({
        at,
        on: doc.id,
        label: t("docActions"),
        choices: first.length
          ? [...first, ...own.map((one, index) => (index ? one : { ...one, apart: true }))]
          : own,
      });
    });

  const listHands: ListHands = {
    edit: setEditingList,
    gone: (list) => {
      if (chosen.list === list) setChosen({ named: "lists" });
      tasksChanged();
    },
    fail: (e) => setError(saidPlainly(e)),
  };

  const listMenu = (list: List, at: { x: number; y: number }) =>
    withBars("list", list.id, { list: list.id }, setError, (theirs) =>
      setMenu({
        at,
        on: list.id,
        label: t("listActions"),
        choices: [...listChoices(list, data.counts[list.id] ?? 0, listHands), ...theirs],
      }),
    );

  const taskMenu = (task: Task, at: { x: number; y: number }) =>
    withBars("task", task.id, { task: task.id }, setError, (theirs) =>
      setMenu({
        at,
        on: task.id,
        label: t("taskDoings"),
        choices: [
          ...taskChoices(task, { noted, fail: (e) => setError(saidPlainly(e)) }),
          ...theirs,
        ],
      }),
    );

  const shown = found?.tasks ?? (chosen.named === "search" ? NOTHING : data.tasks);

  const shut = () => {
    setReturning(selected ?? null);
    setSelected(undefined);
  };

  const wholes = joined(found?.wholes, data.wholes);
  const standings = joined(found?.standings, data.standings);
  const paces = joined(found?.paces, data.paces);
  const heldUp = joined(found?.held_up, data.held_up);
  const detailing = (one: Task) =>
    detailOf(one, {
      data,
      wholes,
      paces,
      act,
      marking,
      dropping,
      wipe,
      shut,
      close: () => setSelected(undefined),
      openDoc,
      opening,
      say,
      noted,
      fail: (e) => setError(saidPlainly(e)),
      failWith: setError,
      papers: papers.docs,
    });

  const opening = (one: Task) => {
    show(one);
    setSelected(one.id);
  };

  const goTo = (next: Chosen) => {
    setChosen(next);
    setQuery("");
    setSelected(undefined);
    setFound(null);
    setError(null);
  };

  const letGoFor = (next: Chosen) => {
    goTo(next);
    setCameFrom(null);
  };

  const near = selected ?? (chosen.named === "docs" ? chosen.doc : undefined);

  const leaveView = () => {
    setChosen(chosen.before ?? { named: "tasks" });
    if (chosen.besideTask) setSelected(chosen.besideTask);
  };

  const besideThis = (view: Chosen) => {
    setCompanion((was) => (was?.plugin === view.plugin && was?.view === view.view ? null : was));
    goTo({
      ...view,
      near,
      besideTask: selected,
      before: chosen,
    });
  };

  const toPlugin = (next: Chosen) => {
    const there = chosen.named === "plugin" && chosen.plugin === next.plugin;
    if (!there || chosen.view !== next.view) besideThis(next);
  };

  // Asked for from its own page in front, it leaves the front for the side.
  const accompany = (next: Companion) => {
    const front =
      chosen.named === "plugin" && chosen.plugin === next.plugin && chosen.view === next.view;
    setCompanion((was) => (was?.plugin === next.plugin && was.view === next.view ? was : next));
    focusTo(false);
    if (front) leaveView();
  };

  // Ideas, the diary and Agents hold no common document, so what is made while one of theirs is open goes in no folder.
  const sheet = papers.docs.find((one) => chosen.named === "docs" && one.file === chosen.doc);
  const own = sheet ? placeOf(sheet, papers, board) : "plain";
  // In a folder of Agents its own menu still offers its rules, and one no longer on the shelves takes nothing.
  const stood = papers.folders.find((one) => one.id === state.here)?.id;
  const makesIn =
    own === "plain" || (own === "agents" && inAgents(stood, papers.folders)) ? stood : undefined;

  const choose = (next: Chosen) => (next.named === "plugin" ? toPlugin(next) : letGoFor(next));

  const toFolder = (root: FolderPlace) => {
    if (root !== AGENTS_AT) {
      setHere(root);
      return choose({ named: "docs" });
    }
    const at = agentsRoot(papers.folders);
    setHere(at?.id);
    choose(at ? { named: "docs" } : { named: "docs", root });
  };

  const toRow = ({ kind, title }: TypeRow) => {
    const opening = (): Promise<string> => {
      if (kind === "diary") return diaryToday().then((today) => today.page);
      return kind === "ideas" ? brainstormBegun(title) : pluginSheetBegun(kind, title);
    };
    return opening()
      .then((doc) => {
        papersChanged();
        choose({ named: "docs", doc });
      })
      .catch((e) => setError(saidPlainly(e)));
  };

  return {
    ...state,
    makesIn,
    data,
    task,
    open,
    taggedDocs,
    ...laid,
    remember,
    wipe,
    hands,
    listHands,
    listMenu,
    taskMenu,
    hereMenu,
    folderMenu,
    rowMenu,
    agentsMenu,
    pluginViewMenu,
    docMenu,
    shown,
    shut,
    wholes,
    standings,
    paces,
    heldUp,
    detailing,
    opening,
    choose,
    near,
    leaveView,
    accompany,
    toFolder,
    toRow,
  };
}

// A part is seen inside its project, so the whole and its other parts come with it and nothing else.
export const seeing = (one: Task): Chosen =>
  one.part_of
    ? { named: "tasks", slice: "all", wholes: [one.part_of] }
    : one.list
      ? { named: "lists", list: one.list }
      : { named: "tasks", slice: "all" };

export type Desk = ReturnType<typeof deskOf>;

const Shared = createContext<Desk | null>(null);

export const DeskProvider = Shared.Provider;

export const useDeskIfAny = (): Desk | null => useContext(Shared);

export const useDesk = (): Desk => {
  const desk = useContext(Shared);
  if (!desk) throw new Error("the desk was read outside the window");
  return desk;
};

const ACTING = [
  "act",
  "dropping",
  "marking",
  "markingAway",
  "load",
  "choose",
  "say",
  "noted",
  "setError",
  "setSelected",
  "setChosen",
  "setHere",
  "setMenu",
  "papersChanged",
  "opening",
  "openDoc",
  "hangIt",
] as const;

export type DeskActs = Pick<Desk, (typeof ACTING)[number] | "carries" | "paging">;

const Acting = createContext<DeskActs | null>(null);

export const DeskActsProvider = Acting.Provider;

// The same hands for the window's whole life, so what only acts is not drawn again with the desk.
export const useDeskActsHeld = (state: State, desk: Desk | null): DeskActs => {
  const live = useRef(desk);
  useLayoutEffect(() => {
    live.current = desk;
  });
  const [acts] = useState(() => {
    const hands: Record<string, unknown> = { carries: state.carries, paging: state.paging };
    for (const name of ACTING) {
      hands[name] = (...args: unknown[]) =>
        (live.current?.[name] as ((...args: unknown[]) => unknown) | undefined)?.(...args);
    }
    return hands as DeskActs;
  });
  return acts;
};

export const useDeskActsIfAny = (): DeskActs | null => useContext(Acting) ?? use(Shared);

export const useDeskActs = (): DeskActs => {
  const acts = useDeskActsIfAny();
  if (!acts) throw new Error("the desk's hands were asked for outside the window");
  return acts;
};
