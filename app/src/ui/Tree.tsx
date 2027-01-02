import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { platform } from "tisty-platform";
import {
  agentsDrawn,
  agentsIcon,
  agentsNamed,
  agentsSaid,
  agentsTree,
  folderShown,
  inAgents,
  ofAnother,
} from "../agentsSync";
import { DEEPEST, type Filed, type Folded, type Papers } from "../core";
import { wallFor } from "../folders";
import { AGENTS, agentsHidden, rowKey, useHidden } from "../hiding";
import { led } from "../leading";
import { fill, perCount, t } from "../locales";
import { docPlace, placeOf, rulesOf, useRuling } from "../places";
import { runAdd } from "../plugins/calls/interface/treeAdding";
import { type Gathered, useTyped } from "../plugins/calls/interface/typed";
import { type FolderPlace, folderHides, folderLook, useFolderKept } from "../plugins/kept/folders";
import { folderWays, seeFolderWays } from "../plugins/kept/folderWays";
import { useItems } from "../plugins/kept/items";
import { official } from "../plugins/kept/opened";
import { countLabelOf, countOf, type TypeRow } from "../plugins/kept/rows";
import { AGENTS_AT } from "../plugins/kept/stands";
import { useTrees } from "../plugins/kept/trees";
import PausedMark from "../plugins/running/PausedMark";
import { AGENTS_FOLDER, useWaitsFor } from "../plugins/running/waiting";
import { compactedBy } from "../tidying";
import { clientNamed } from "../who";
import type { RowOf } from "./AgentGroupRows";
import { agentsPaint, folderPaint, useAgentsStage } from "./AgentsMark";
import { FolderMark } from "./AssistantMark";
import { inSkill, NO_ROWS, type SkillGroup, UNREAD_ROWS, useAgentRows } from "./agentRows";
import {
  type Carried,
  fits,
  type Kind,
  LOOSE,
  marked,
  type Spot,
  settled,
  speedAt,
  stepOf,
  type Where,
  zoneIn,
} from "./dragging";
import Glyph from "./Glyph";
import { letterOf, modKey, shortcut } from "./macKeys";
import PluginTreeRows, { type TreeDraw } from "./PluginTreeRows";
import RowDot from "./RowDot";
import Grip from "./TreeGrip";
import type { Sections } from "./TreeSection";
import TreeStandIn from "./TreeStandIn";
import TraceRow, { type Shelf, shelvesOf } from "./TreeTrace";
import TreeTypeRow, { RowCount, RowGlyph } from "./TreeTypeRow";
import { pagesIn, remembered, standingIn, treeIndex } from "./treeIndex";
import { laidOver, type Put, waitsBehind } from "./treeLaying";

const STIRS = 4;

const isHome = (folder: Folded): boolean => !!folder.agents?.computer && folder.agents.mine;

const rowTone = (folder: Folded, faint: boolean): string =>
  `relative${faint ? " text-faint" : ""}${isHome(folder) ? " mt-2 border-t border-hair pt-2" : ""}`;

const guestSaid = (doc: Filed) => {
  if (doc.editing && doc.guest) return fill("guestEditing", doc.guest);
  return doc.guest ? fill("guestDoc", doc.guest) : t("guestDocPlain");
};

type Folds = ReturnType<typeof useFolds>;

/** Which folders and documents stand open; kept by whoever outlives the tree, so Settings does not shut them. */
export const useFolds = () => {
  // Nothing arrives open: with two hundred documents a tree that unfolds itself is a wall.
  const [opened, setOpened] = useState<Set<string>>(new Set());
  const [spread, setSpread] = useState<Set<string>>(new Set());
  const [shut, setShut] = useState<Set<string>>(new Set());
  return { opened, setOpened, spread, setSpread, shut, setShut };
};

interface Props {
  papers: Papers;
  folds?: Folds;
  pinned?: string | null;
  /// The document each row of a type opens, read from the whole library when a filter hides part of it.
  mains?: ReadonlyMap<string, string>;
  ideasMarked?: number;
  unfolded?: boolean;
  reveal?: { folder: string; at: number } | null;
  open?: string;
  here?: string | null;
  /// The row whose menu is open, so a right click says which one it landed on.
  acting?: string | null;
  onOpen: (doc: Filed) => void;
  onRow?: (row: TypeRow) => void;
  onRowMenu?: (row: TypeRow, at: { x: number; y: number }) => void;
  onAgentsMenu?: (at: { x: number; y: number }) => void;
  onFile: (doc: string, folder?: string, before?: string) => void;
  onPage?: (doc: string, pageOf: string) => void;
  onHere?: (folder?: string) => void;
  /// The page of a folder not made yet, which only the plugin that keeps it can show.
  onRoot?: (root: FolderPlace) => void;
  onMove?: (folder: string, parent?: string, before?: string) => void;
  onFolderMenu?: (folder: Folded, at: { x: number; y: number }) => void;
  onHereMenu?: (at: { x: number; y: number }) => void;
  onDocMenu?: (doc: Filed, at: { x: number; y: number }) => void;
  /// The documents picked with Ctrl or Shift and a click, for one action over all of them.
  picked?: ReadonlySet<string>;
  onPicked?: (docs: string[]) => void;
  onDelete?: (row: { id: string; kind: "doc" | "folder" }) => void;
  onRename?: (folder: Folded) => void;
  onTrouble?: (text: string) => void;
}

export default function Tree({
  papers,
  folds,
  pinned,
  mains,
  ideasMarked,
  unfolded = false,
  reveal,
  open,
  here,
  acting,
  onOpen,
  onRow,
  onRowMenu,
  onAgentsMenu,
  onFile,
  onPage,
  onHere,
  onRoot,
  onMove,
  onFolderMenu,
  onHereMenu,
  onDocMenu,
  picked,
  onPicked,
  onDelete,
  onRename,
  onTrouble,
}: Props) {
  useRuling();
  const { gathered, holds, opening } = useTyped(papers.docs, pinned, mains);
  const items = useItems();
  const { root, stage } = useAgentsStage(papers);
  const hidden = useHidden();
  // While the sidebar is sifted everything shows, so a match never sits behind a hidden row.
  const veiled = (key: string) => !unfolded && hidden.includes(key);
  const agentsVeiled = !unfolded && agentsHidden(hidden, root);
  const keeper = useFolderKept("agents");
  const paused = useWaitsFor(AGENTS_FOLDER);
  const paged = keeper?.tree.page !== undefined;
  const look = folderLook("agents", keeper);
  const unborn = paged && !root && !agentsVeiled && !unfolded;
  const read = useAgentRows(papers);
  const trees = useTrees(papers);
  const { folders } = papers;
  // A folder that moved, or went, may go with another plugin now, or with none.
  useEffect(() => {
    if (folderWays().chosen.length > 0) void seeFolderWays().catch(() => undefined);
  }, [folders]);
  const hosted = trees.get(AGENTS_AT) ?? null;
  // With no plugin that draws them, the documents of AGENTS stand in their folders like any other.
  const agentRows = hosted ? read : NO_ROWS;
  // The files of a skill would show loose for a moment and then fold under its name.
  const gathering = agentRows === UNREAD_ROWS;
  // Where the rows are not read, the core is the one to tell an agent's file from a common document.
  const mayBeOfAgents = (doc: Filed) =>
    hosted && !gathering ? agentRows.has(doc.file) : inAgents(doc.folder, papers.folders);
  const laid = useMemo(
    () => laidOver(trees, papers, agentRows, root),
    [trees, papers, agentRows, root],
  );
  // What a plugin draws in its rows is not drawn again where it is kept.
  const projected = laid.apart;
  const index = useMemo(() => treeIndex(papers.docs), [papers.docs]);
  const own = useFolds();
  const { opened, setOpened, spread, setSpread, shut, setShut } = folds ?? own;
  const [over, setOver] = useState<string | null>(null);
  const [lifted, setLifted] = useState<{ id: string; kind: "doc" | "folder"; name: string } | null>(
    null,
  );
  const [reached, setReached] = useState<string | null>(null);
  const listed = useRef<HTMLDivElement>(null);

  const rows = () => Array.from(listed.current?.querySelectorAll<HTMLElement>("[data-row]") ?? []);

  const [carried, setCarried] = useState<Carried | null>(null);
  const holding = useRef<(Carried & { x: number; y: number; on: boolean }) | null>(null);
  const took = useRef(false);
  const pointed = useRef<{ x: number; y: number } | null>(null);
  const rolling = useRef(0);
  const rolled = useRef(0);

  const spotAt = (x: number, y: number): { spot: Spot; where: Where; lights?: string } | null => {
    const el = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-drop]");
    if (!el) return null;
    const box = el.getBoundingClientRect();
    const line = (el.dataset.dropLine ?? "").split("/").filter(Boolean);
    const spot: Spot = {
      id: el.dataset.drop ?? "",
      kind: (el.dataset.dropKind as Kind) ?? "doc",
      parent: el.dataset.dropParent || undefined,
      next: el.dataset.dropNext || undefined,
      holds: el.dataset.dropHolds === "yes",
      line,
      depth: line.length,
    };
    const lights = el.dataset.dropLights;
    if (lights) return { spot, where: "in", lights };
    const thirds = spot.kind === "folder" || spot.holds;
    return { spot, where: zoneIn(box.top, box.height, y, thirds) };
  };

  const lineTo = (parent: string | null): string[] => {
    const all: string[] = [];
    let at = parent;
    while (at) {
      all.unshift(at);
      at = papers.folders.find((one) => one.id === at)?.parent ?? null;
      if (all.length > DEEPEST) break;
    }
    return all;
  };

  const tallOf = (id: string): number => {
    const kids = under(id);
    return 1 + Math.max(0, ...kids.map((one) => tallOf(one.id)));
  };

  const stays = (folder: string) =>
    inAgents(folder, papers.folders) && folderHides("agents").includes("move");

  const grab = (e: React.PointerEvent, id: string, kind: Kind) => {
    if (e.button !== 0 || e.ctrlKey) return;
    took.current = false;
    setLifted(null);
    if (kind === "folder" && stays(id)) return;
    const tall = kind === "folder" ? tallOf(id) : 0;
    const doc = kind === "doc" ? papers.docs.find((one) => one.id === id) : undefined;
    const walled =
      kind === "folder"
        ? wallFor(papers.folders, id)
        : doc && mayBeOfAgents(doc)
          ? undefined
          : agentsTree(papers.folders);
    const home = doc?.folder ?? undefined;
    holding.current = { id, kind, tall, walled, home, x: e.clientX, y: e.clientY, on: false };
    // The rows tell only what stands in Agents: an agent's file outside it is the core's to tell.
    if (!doc || !walled?.size) return;
    docPlace(doc.file)
      .then(({ agentsFile }) => {
        if (agentsFile && holding.current?.id === id) holding.current.walled = undefined;
      })
      .catch(() => {});
  };

  const tapped = (go: (e: React.MouseEvent) => void) => (e: React.MouseEvent) => {
    if (took.current) {
      took.current = false;
      return;
    }
    go(e);
  };

  const anchor = useRef<string | null>(null);
  const isDoc = (id: string) => papers.docs.some((one) => one.id === id);

  // The documents drawn from the last one picked to `id`, rows of other kinds skipped.
  const runTo = (id: string): string[] | null => {
    const order = rows()
      .map((row) => row.dataset.row ?? "")
      .filter(isDoc);
    const ends = [order.indexOf(anchor.current ?? ""), order.indexOf(id)];
    if (ends.includes(-1)) return null;
    const [from, to] = [Math.min(...ends), Math.max(...ends)];
    return order.slice(from, to + 1);
  };

  // Shift and an arrow picks from where it began to the row it lands on, as Shift and a click does.
  const stretch = (from: string, by: number) => {
    if (!onPicked) return;
    const all = rows();
    const to = all[all.findIndex((row) => row.dataset.row === from) + by]?.dataset.row;
    if (!to || !isDoc(to)) return;
    if (!anchor.current || !picked?.has(anchor.current)) anchor.current = isDoc(from) ? from : to;
    onPicked(runTo(to) ?? [to]);
  };

  // Ctrl or Cmd adds one, Shift adds the run since the last one; a plain click lets them all go.
  const picking = (e: React.MouseEvent, id: string): boolean => {
    if (!onPicked) return false;
    const now = new Set(picked ?? []);
    if (e.ctrlKey || e.metaKey) {
      if (now.has(id)) now.delete(id);
      else now.add(id);
      anchor.current = id;
      onPicked([...now]);
      return true;
    }
    if (e.shiftKey && anchor.current) {
      const run = runTo(id);
      if (run) onPicked([...new Set([...now, ...run])]);
      return true;
    }
    anchor.current = id;
    if (now.size) onPicked([]);
    return false;
  };

  const lit = (x: number, y: number) => {
    const held = holding.current;
    const found = spotAt(x, y);
    const takes = found && held && (found.spot.id === LOOSE || fits(held, found.spot, found.where));
    setOver(takes && found ? (found.lights ?? marked(found.spot, found.where)) : null);
  };

  const roll = (now: number) => {
    const at = pointed.current;
    const sheet = listed.current?.closest<HTMLElement>(".scroller");
    const since = rolled.current ? (now - rolled.current) / 1000 : 0;
    rolled.current = now;
    if (at && sheet && since) {
      const box = sheet.getBoundingClientRect();
      const by = stepOf(speedAt(box.top, box.bottom, at.y), since);
      if (by) {
        const was = sheet.scrollTop;
        sheet.scrollTop = Math.max(0, was + by);
        if (sheet.scrollTop !== was) lit(at.x, at.y);
      }
    }
    rolling.current = requestAnimationFrame(roll);
  };

  const stopRolling = () => {
    cancelAnimationFrame(rolling.current);
    rolling.current = 0;
    rolled.current = 0;
    pointed.current = null;
  };

  useEffect(() => {
    const moved = (e: PointerEvent) => {
      const held = holding.current;
      if (!held) return;
      if (!held.on) {
        if (Math.hypot(e.clientX - held.x, e.clientY - held.y) < STIRS) return;
        held.on = true;
        setCarried({ id: held.id, kind: held.kind, tall: held.tall, walled: held.walled });
        if (!rolling.current) rolling.current = requestAnimationFrame(roll);
      }
      e.preventDefault();
      pointed.current = { x: e.clientX, y: e.clientY };
      lit(e.clientX, e.clientY);
    };

    const dropped = (e: PointerEvent) => {
      const held = holding.current;
      holding.current = null;
      stopRolling();
      if (!held?.on) return;
      took.current = true;
      setCarried(null);
      setOver(null);
      const found = spotAt(e.clientX, e.clientY);
      const move = settled(
        { id: held.id, kind: held.kind, tall: held.tall, walled: held.walled, home: held.home },
        found?.spot ?? null,
        found?.where ?? "in",
      );
      if (!move) return;
      if (move.pageOf) return onPage?.(move.moved, move.pageOf);
      if (move.kind === "doc") return onFile(move.moved, move.folder, move.before);
      onMove?.(move.moved, move.folder, move.before);
    };

    const quit = () => {
      if (holding.current?.on) took.current = true;
      holding.current = null;
      stopRolling();
      setCarried(null);
      setOver(null);
    };

    const let_go = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (!holding.current?.on) return;
      e.preventDefault();
      e.stopPropagation();
      quit();
      setLifted(null);
    };

    const swallow = (e: MouseEvent) => {
      if (!took.current) return;
      took.current = false;
      e.preventDefault();
      e.stopPropagation();
    };

    const pressed = () => {
      took.current = false;
    };

    const slid = () => {
      const at = pointed.current;
      if (at && holding.current?.on) lit(at.x, at.y);
    };

    window.addEventListener("pointerdown", pressed, true);
    window.addEventListener("pointermove", moved);
    window.addEventListener("pointerup", dropped);
    window.addEventListener("pointercancel", quit);
    window.addEventListener("keydown", let_go, true);
    window.addEventListener("click", swallow, true);
    window.addEventListener("scroll", slid, true);
    return () => {
      window.removeEventListener("pointerdown", pressed, true);
      window.removeEventListener("pointermove", moved);
      window.removeEventListener("pointerup", dropped);
      window.removeEventListener("pointercancel", quit);
      window.removeEventListener("keydown", let_go, true);
      window.removeEventListener("click", swallow, true);
      window.removeEventListener("scroll", slid, true);
    };
  });

  useEffect(() => () => cancelAnimationFrame(rolling.current), []);

  const answered = useRef(0);
  useEffect(() => {
    if (!reveal || reveal.at === answered.current) return;
    answered.current = reveal.at;
    const way = lineTo(reveal.folder);
    setOpened((were) => new Set([...were, ...way]));
    requestAnimationFrame(() =>
      listed.current
        ?.querySelector<HTMLElement>(`[data-row="${reveal.folder}"]`)
        ?.scrollIntoView({ block: "nearest" }),
    );
  });

  useEffect(() => {
    if (reached && !listed.current?.querySelector(`[data-row="${reached}"]`)) setReached(null);
  });

  // What holds the open document opens once when it is opened, and folds again when asked.
  const shownOpen = useRef<string | undefined>(undefined);
  useEffect(() => {
    if (!open || shownOpen.current === open) return;
    const doc = papers.docs.find((one) => one.file === open);
    if (!doc) return;
    const up = doc.pageOf ? papers.docs.find((one) => one.id === doc.pageOf) : undefined;
    // Until it is known who draws its type, nobody knows which row holds it.
    if (opening && holds(up ?? doc)) return;
    shownOpen.current = open;
    const kept = gathered.find(({ under: held }) => held.includes(up ?? doc));
    const row = agentRows.get(doc.file);
    const holders = [
      up?.id,
      kept && (kept.main?.id ?? rowKey(kept.row.kind)),
      row?.skill ? `skill:${doc.folder ?? ""}:${row.level}:${row.skill}` : undefined,
      ...[...laid.rows.values()].flatMap((put) => waitsBehind(put.rows, doc.id) ?? []),
    ].filter((one): one is string => Boolean(one));
    if (holders.length) setSpread((were) => new Set([...were, ...holders]));
  });

  const stops = (id: string) => (reached ?? first) === id;

  const walk = (from: string, by: number) => {
    const all = rows();
    const now = all.findIndex((row) => row.dataset.row === from);
    const next = all[now + by];
    if (!next) return;
    setReached(next.dataset.row ?? null);
    next.focus();
  };

  // The arrows step a row, Home and End go to the first and the last: every row walks the same.
  const stepped = (e: React.KeyboardEvent, from: string): boolean => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      walk(from, e.key === "ArrowDown" ? 1 : -1);
      return true;
    }
    if (e.key !== "Home" && e.key !== "End") return false;
    e.preventDefault();
    const all = rows();
    const to = e.key === "Home" ? all[0] : all[all.length - 1];
    if (to) walk(to.dataset.row ?? "", 0);
    return true;
  };

  // A row drawn only, never a folder: the keys walk it like any other, and nothing is dropped on it.
  const rowOf: RowOf = (key) =>
    ({
      "data-row": key,
      tabIndex: stops(key) ? 0 : -1,
      onFocus: () => setReached(key),
      onKeyDown: (e: React.KeyboardEvent) => stepped(e, key),
    }) as ReturnType<RowOf>;

  const land = (folder?: string) => {
    if (!lifted) return;
    if (lifted.kind === "folder" && lifted.id === folder) return;
    setLifted(null);
    if (lifted.kind === "doc") return onFile(lifted.id, folder);
    onMove?.(lifted.id, folder);
  };

  const typed = (
    e: React.KeyboardEvent,
    row: { id: string; kind: "doc" | "folder"; name: string },
    place?: string,
  ) => {
    if (e.shiftKey && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
      e.preventDefault();
      const by = e.key === "ArrowDown" ? 1 : -1;
      stretch(row.id, by);
      return walk(row.id, by);
    }
    if (stepped(e, row.id)) return;
    if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
      e.preventDefault();
      const box = (e.target as HTMLElement).getBoundingClientRect();
      const at = { x: box.left + 24, y: box.bottom };
      if (row.kind === "doc") {
        const doc = papers.docs.find((one) => one.id === row.id);
        if (doc) onDocMenu?.(doc, at);
      } else if (row.id === "unfiled") {
        onHereMenu?.(at);
      } else {
        const folder = papers.folders.find((one) => one.id === row.id);
        if (folder) onFolderMenu?.(folder, at);
      }
      return;
    }
    const deleting = platform.keys.deletes(e);
    if (deleting && row.id !== "unfiled") {
      e.preventDefault();
      // As its menu: an archived folder comes back before it can go.
      const shelved =
        row.kind === "folder" && papers.folders.some((one) => one.id === row.id && one.away);
      return shelved || onDelete?.({ id: row.id, kind: row.kind });
    }
    if (e.key === "F2" && row.kind === "folder") {
      e.preventDefault();
      // As its menu: a folder of Agents is named after its assistant, and one archived waits to come back.
      const folder = papers.folders.find((one) => one.id === row.id);
      return folder && !folder.away && !inAgents(folder.id, papers.folders) && onRename?.(folder);
    }
    if (e.key === "Escape" && picked?.size) {
      e.preventDefault();
      return onPicked?.([]);
    }
    if (e.key === "Escape" && lifted) {
      e.preventDefault();
      return setLifted(null);
    }
    if (
      modKey(e) &&
      letterOf(e) === "x" &&
      row.id !== "unfiled" &&
      !(row.kind === "folder" && stays(row.id)) &&
      !papers.docs.some(
        (one) =>
          one.id === row.id &&
          (one.pageOf ||
            (one.away && !one.archived) ||
            holds(one) ||
            !rulesOf(placeOf(one, papers, pinned)).moves),
      )
    ) {
      e.preventDefault();
      return setLifted(row);
    }
    if (modKey(e) && letterOf(e) === "v" && row.kind === "folder") {
      e.preventDefault();
      return land(place);
    }
    const unfolds = pagesOf(row.id).length > 0 || rowOpenedBy.get(row.id)?.under.length;
    if (row.kind === "doc" && unfolds) {
      if (e.key === "ArrowRight" && !spread.has(row.id)) {
        e.preventDefault();
        return unfold(row.id);
      }
      if (e.key === "ArrowLeft" && spread.has(row.id)) {
        e.preventDefault();
        return unfold(row.id);
      }
    }
    if (row.kind === "folder" && row.id !== "unfiled") {
      if (e.key === "ArrowRight" && !opened.has(row.id)) {
        e.preventDefault();
        return fold(row.id);
      }
      if (e.key === "ArrowLeft" && opened.has(row.id)) {
        e.preventDefault();
        return fold(row.id);
      }
    }
  };

  const ICON = 18;
  const STEP = 15;
  const SPINE = 8 + ICON / 2;

  const shortcuts = (kind: "doc" | "folder" | "page") =>
    kind === "page"
      ? "Shift+F10"
      : lifted && kind === "folder"
        ? "Control+V Control+X Shift+F10"
        : "Control+X Shift+F10";

  // What a fold hides is no longer seen, so nothing stays picked under it.
  const fold = (id: string) => {
    if (picked?.size) onPicked?.([]);
    if (opened.has(id)) setReached(id);
    setOpened((were) => turned(were, id));
  };

  const sections: Sections = {
    shut: (key) => !unfolded && shut.has(key),
    turn: (key) => {
      if (picked?.size) onPicked?.([]);
      if (!shut.has(key)) setReached(key);
      setShut((were) => turned(were, key));
    },
  };

  // A document arrives shut: its pages are inside it, not a level of the tree standing open.
  const unfold = (id: string) => {
    if (!spread.has(id)) setReached(id);
    setSpread((were) => turned(were, id));
  };

  const turned = (were: Set<string>, id: string) => {
    const now = new Set(were);
    if (now.has(id)) now.delete(id);
    else now.add(id);
    return now;
  };

  const shelved = (folder: string | null) =>
    papers.folders.some((one) => one.id === folder && one.away);

  const under = (parent: string | null) =>
    papers.folders.filter((one) => one.parent === parent && one.away === shelved(parent));

  const rowsShown = gathered.filter(
    ({ row, main, under: held }) =>
      !veiled(rowKey(row.kind)) &&
      Boolean(main || onRow) &&
      (!unfolded || Boolean(main) || held.length > 0),
  );
  const rowOpenedBy = new Map(gathered.flatMap((one) => (one.main ? [[one.main.id, one]] : [])));

  const drawnUnder = (parent: string | null) =>
    agentsDrawn(under(parent), papers.folders, root).filter(
      (one) =>
        one.away ||
        (!veiled(one.id) && !(one.id === root && agentsVeiled) && !laid.folders.has(one.id)),
    );

  // Only a row the tree draws can hold the tab stop: a page or a book folded away never would.
  const first =
    (rowsShown[0] && (rowsShown[0].main?.id ?? rowKey(rowsShown[0].row.kind))) ??
    drawnUnder(null)[0]?.id ??
    (unborn ? AGENTS : undefined) ??
    "unfiled";

  const inside = remembered((folder: string | null) =>
    standingIn(index, folder).filter(
      (one) => !holds(one) && !projected.has(one.id) && one.away === shelved(folder),
    ),
  );

  const pagesOf = (id: string) => pagesIn(index, id);

  /// The shelf keeps the whole of a folder that was put away, and the loose ones under it in a row.
  const shelves = papers.folders.filter(
    (one) => one.archived && !papers.folders.some((up) => up.id === one.parent && up.away),
  );

  const away = papers.docs.filter((one) => one.away && !one.pageOf && !shelved(one.folder ?? null));

  const folderNamed = (id: string) => papers.folders.find((one) => one.id === id);

  const namesOf = (id: string) => lineTo(id).map((at) => folderNamed(at)?.name ?? "");

  const sameWay = (one: string[], two: string[]) =>
    one.length === two.length && one.every((name, at) => name === two[at]);

  const pathOf = (doc: Filed): string[] => {
    if (doc.folder && folderNamed(doc.folder)) return lineTo(doc.folder);
    const was = doc.folderWas ?? [];
    const again = was.length
      ? papers.folders.find((one) => !one.away && sameWay(namesOf(one.id), was))
      : undefined;
    return again ? lineTo(again.id) : [];
  };

  const shelfOf = (doc: Filed) => {
    const path = pathOf(doc);
    const named = path.length ? namesOf(path[path.length - 1]) : (doc.folderWas ?? []);
    return [...named, "\u0000", ...path].join("/");
  };

  const traced = (shelf: Shelf, depth: number): React.ReactNode => {
    const key = `trace:${shelf.key}`;
    const mark = shelf.folder ? (
      <span className={`flex items-center ${folderPaint(shelf.folder)}`}>
        <FolderMark folder={shelf.folder} root={root} className="h-[15px] w-[15px]" />
      </span>
    ) : (
      <Glyph name="folder" className="h-[15px] w-[15px]" />
    );
    return (
      <TraceRow
        key={key}
        id={key}
        name={shelf.name}
        mark={mark}
        why={t(shelf.folder ? "folderTraceWhy" : "folderTraceGone")}
        depth={depth}
        step={STEP}
        spine={SPINE}
        closed={!unfolded && !opened.has(key)}
        onTurn={() => fold(key)}
        rowOf={rowOf}
      >
        {shelf.docs.map((doc) => paper(doc, depth + 1))}
        {shelf.nodes.map((one) => traced(one, depth + 1))}
      </TraceRow>
    );
  };

  const pathed = () => {
    const sorted = [...away].sort((one, two) => shelfOf(one).localeCompare(shelfOf(two)));
    const top = shelvesOf(sorted, pathOf, folderNamed, (folder) =>
      folderShown(folder, papers.folders),
    );
    return [...top.docs.map((doc) => paper(doc, 1)), ...top.nodes.map((one) => traced(one, 1))];
  };

  const takesPages = (doc: Filed) => !doc.pageOf && !doc.away && Boolean(onPage);

  const nextOf = <T extends { id: string }>(all: T[], id: string) => {
    const at = all.findIndex((one) => one.id === id);
    return at < 0 ? undefined : all[at + 1]?.id;
  };

  const paper = (
    doc: Filed,
    depth: number,
    page = false,
    inGroup = false,
    trail: ReactNode = null,
  ) => {
    const rules = rulesOf(placeOf(doc, papers, pinned));
    // Drawn under its row and not in its folder, it neither leaves it by hand nor has neighbours there.
    const moves = rules.moves && !holds(doc);
    const row = page ? undefined : agentRows.get(doc.file);
    const opens = page ? undefined : rowOpenedBy.get(doc.id);
    const counted = opens && countLabelOf(opens.row, items);
    const said = laid.said.get(doc.id);
    const whom = said?.note;
    const name = row
      ? inGroup
        ? inSkill(row)
        : row.label
      : opens
        ? opens.row.title
        : doc.title || t("untitledDoc");
    const worn = page || opens ? { mark: null, rest: name } : led(name);
    const pages = pagesOf(doc.id);
    const kin = opens?.under ?? [];
    const holdsSome = pages.length > 0 || kin.length > 0;
    const closed = !unfolded && !spread.has(doc.id);
    const taken = over === doc.id || picked?.has(doc.id);
    const washed = acting === doc.id ? "bg-active" : taken ? "bg-accent-soft" : "";
    const mark = worn.mark ? (
      <span className="text-[12.5px] leading-none">{worn.mark}</span>
    ) : opens ? (
      <RowGlyph row={opens.row} />
    ) : (
      <Glyph
        name={
          (page ? undefined : said?.icon) ??
          (page ? (doc.archived ? "archive" : "alignleft") : "page")
        }
        className={page ? "h-[11px] w-[11px] opacity-70" : "h-[13px] w-[13px]"}
      />
    );
    return (
      <li key={doc.id} className="relative">
        <div
          data-drop={
            page || inGroup || projected.has(doc.id) || doc.away || !moves ? undefined : doc.id
          }
          data-drop-kind="doc"
          data-drop-parent={doc.folder ?? ""}
          data-drop-next={nextOf(inside(doc.folder ?? null), doc.id) ?? ""}
          data-drop-holds={takesPages(doc) && rules.pages ? "yes" : "no"}
          data-drop-line={lineTo(doc.folder ?? null).join("/")}
          className={`group/row relative flex items-center rounded-md ${washed}${
            over === `${doc.id}:before`
              ? " before:absolute before:inset-x-0 before:-top-px before:h-0.5 before:rounded-full before:bg-accent"
              : ""
          }${
            over === `${doc.id}:after`
              ? " after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:rounded-full after:bg-accent"
              : ""
          }`}
          onContextMenu={(e) => {
            if (!onDocMenu) return;
            e.preventDefault();
            onDocMenu(doc, { x: e.clientX, y: e.clientY });
          }}
        >
          {holdsSome ? (
            <Grip
              at={8 + depth * STEP}
              open={!closed}
              label={fill(closed ? "showPages" : "hidePages", name)}
              controls={`pages-${doc.id}`}
              onPress={() => unfold(doc.id)}
            >
              {mark}
            </Grip>
          ) : (
            <span
              aria-hidden="true"
              className="grid h-5 w-[18px] shrink-0 place-items-center text-faint"
              style={{ marginLeft: `${8 + depth * STEP}px` }}
            >
              {mark}
            </span>
          )}
          <button
            type="button"
            onPointerDown={(e) => !page && moves && grab(e, doc.id, "doc")}
            data-row={doc.id}
            tabIndex={stops(doc.id) ? 0 : -1}
            onFocus={() => setReached(doc.id)}
            onKeyDown={(e) => typed(e, { id: doc.id, kind: "doc", name })}
            aria-keyshortcuts={shortcuts(page ? "page" : "doc")}
            onClick={tapped((e) => !picking(e, doc.id) && onOpen(doc))}
            title={row ? `${row.level} · ${row.name}` : undefined}
            aria-label={
              picked?.has(doc.id)
                ? fill("pickedIs", name)
                : lifted?.id === doc.id
                  ? fill("liftedIs", name)
                  : doc.away
                    ? `${name} — ${t("isArchived")}`
                    : doc.flagged
                      ? `${name} — ${t("docFlagged")}`
                      : counted
                        ? `${name} — ${counted}`
                        : name
            }
            aria-current={open === doc.file ? "true" : undefined}
            className={`flex min-w-0 flex-1 items-center gap-1.5 rounded-md py-1 pl-1.5 pr-2 text-left text-[13px] ${
              lifted?.id === doc.id ? "ring-1 ring-accent " : ""
            }${carried?.id === doc.id ? "opacity-45 " : ""}${doc.away ? "text-faint " : ""}${
              open === doc.file
                ? `font-semibold text-accent ${washed ? "" : "bg-accent-soft"}`
                : `${page ? "text-faint" : "text-soft"} hover:bg-hover`
            }`}
          >
            <span className="truncate">{worn.rest}</span>
            {whom && <span className="ml-auto shrink-0 pl-2 text-[11.5px] text-faint">{whom}</span>}
            {doc.gone && (
              <span title={t("goneDoc")} className="shrink-0 text-[9px] text-urgent">
                ⚠
              </span>
            )}
            {doc.goneWithTask && doc.withTask && (
              <span
                title={fill("withTaskMark", doc.withTask.title)}
                className="max-w-[45%] shrink-0 truncate text-[10.5px] text-faint"
              >
                ⌂ {doc.withTask.title}
              </span>
            )}
            {doc.flagged && !doc.away && (
              <span
                title={
                  clientNamed(doc.flagged.via)
                    ? fill("docFlaggedBy", clientNamed(doc.flagged.via) as string)
                    : t("docFlagged")
                }
                className="shrink-0 text-[9px] text-hue-teal"
              >
                ◆
              </span>
            )}
            {opens?.row.kind === "ideas" && ideasMarked !== undefined && ideasMarked > 0 && (
              <span
                title={perCount("ideasMarked", ideasMarked)}
                className="shrink-0 text-[9px] text-hue-teal"
              >
                ◆
              </span>
            )}
            {doc.compacted && !doc.away && (
              <span title={compactedBy(doc)} className="shrink-0 text-[9px] text-hue-teal">
                ◇
              </span>
            )}
            {doc.guest !== null && doc.guest !== undefined && (
              <span title={guestSaid(doc)} className="shrink-0 truncate text-[10.5px] text-faint">
                {doc.guest || t("guestNone")}
              </span>
            )}
            {opens && <RowCount count={countOf(opens.row, items)} label={counted} />}
            {pages.length > 0 && (
              <span className="ml-auto shrink-0 pl-2 text-[11.5px] text-faint">
                {perCount("pagesHeld", pages.length)}
              </span>
            )}
          </button>
          {trail ?? (said?.dot && <RowDot {...said.dot} />)}
        </div>
        {holdsSome && !closed && (
          <span
            aria-hidden="true"
            className="absolute bottom-1 w-px bg-hair"
            style={{ left: `${SPINE + depth * STEP}px`, top: "26px" }}
          />
        )}
        {holdsSome && !closed && (
          <ul id={`pages-${doc.id}`}>
            {pages.map((one) => paper(one, depth + 1, true))}
            {kin.map((one) => paper(one, depth + 1))}
          </ul>
        )}
      </li>
    );
  };

  const skill = (group: SkillGroup, depth: number) => {
    const closed = !unfolded && !spread.has(group.key);
    const mark = <Glyph name="puzzle" className="h-[13px] w-[13px]" />;
    const toggle = fill(closed ? "agentsSkillShow" : "agentsSkillHide", group.label);
    return (
      <li key={group.key} className="relative">
        <div className="group/row relative flex items-center rounded-md">
          <Grip
            at={8 + depth * STEP}
            open={!closed}
            label={toggle}
            controls={`files-${group.key}`}
            onPress={() => unfold(group.key)}
          >
            {mark}
          </Grip>
          <button
            type="button"
            data-row={group.key}
            data-skill=""
            tabIndex={stops(group.key) ? 0 : -1}
            onFocus={() => setReached(group.key)}
            onKeyDown={(e) => {
              const shut = e.key === "ArrowLeft" && !closed;
              if (shut || (e.key === "ArrowRight" && closed)) {
                e.preventDefault();
                return unfold(group.key);
              }
              stepped(e, group.key);
            }}
            onClick={() => unfold(group.key)}
            aria-expanded={!closed}
            aria-controls={`files-${group.key}`}
            aria-label={`${group.label}, ${perCount("agentsSkillFiles", group.docs.length)}`}
            className="flex min-w-0 flex-1 items-center gap-1.5 rounded-md py-1 pl-1.5 pr-2 text-left text-[13px] text-soft hover:bg-hover"
          >
            <span className="truncate">{group.label}</span>
            <span className="ml-auto shrink-0 pl-2 text-[11.5px] text-faint">
              {group.note ??
                laid.said.get(group.docs[0]?.id ?? "")?.note ??
                perCount("agentsSkillFiles", group.docs.length)}
            </span>
          </button>
        </div>
        {!closed && (
          <span
            aria-hidden="true"
            className="absolute bottom-1 w-px bg-hair"
            style={{ left: `${SPINE + depth * STEP}px`, top: "26px" }}
          />
        )}
        {!closed && (
          <ul id={`files-${group.key}`}>
            {group.docs.map((one) => paper(one, depth + 1, false, true))}
          </ul>
        )}
      </li>
    );
  };

  const typeRow = ({ row, main, under: held }: Gathered) => {
    if (main) return paper(main, 0);
    const key = rowKey(row.kind);
    return (
      <TreeTypeRow
        key={key}
        row={row}
        id={key}
        button={rowOf(key)}
        count={countOf(row, items)}
        countLabel={countLabelOf(row, items)}
        open={unfolded || spread.has(key)}
        spine={SPINE}
        onTurn={() => unfold(key)}
        onOpen={() => onRow?.(row)}
        onMenu={onRowMenu && ((at) => onRowMenu(row, at))}
        onWalk={(by) => walk(key, by)}
      >
        {held.length > 0 ? held.map((one) => paper(one, 1)) : undefined}
      </TreeTypeRow>
    );
  };

  // What it stood for takes its place, and the keyboard with it.
  const showMore = (key: string) => {
    const at = rows().findIndex((row) => row.dataset.row === key);
    unfold(key);
    requestAnimationFrame(() => rows()[at]?.focus());
  };

  const homeDraw = {
    step: STEP,
    papers,
    rows: agentRows,
    rowOf,
    paper,
    skill,
    sections,
    more: { open: (key: string) => unfolded || spread.has(key), show: showMore },
  };
  const dropOf: TreeDraw["dropOf"] = (folder, section) => ({
    ...{
      "data-drop": folder,
      "data-drop-kind": "folder",
      "data-drop-holds": "yes",
      "data-drop-line": lineTo(folder).slice(0, -1).join("/"),
      "data-drop-lights": section,
    },
    className: over === section ? "bg-accent-soft" : "",
  });
  const branch = (folder: Folded, depth: number, put?: Put) => {
    const closed = !unfolded && !opened.has(folder.id);
    const isRoot = folder.id === root;
    const shown = folderShown(folder, papers.folders);
    const kids = drawnUnder(folder.id);
    const brought = laid.rows.get(folder.id);
    const given = brought ?? put;
    const papersIn = inside(folder.id).filter((one) => !laid.placed.has(one.id));
    const theirs = ofAnother(folder);
    const rest = () => [
      ...kids.map((child) => branch(child, depth + 1)),
      ...papersIn.map((one) => paper(one, depth + 1)),
    ];
    return (
      <li key={folder.id} className={rowTone(folder, folder.away || theirs)}>
        <div
          data-drop={folder.away ? undefined : folder.id}
          data-drop-kind="folder"
          data-drop-parent={folder.parent ?? ""}
          data-drop-next={nextOf(under(folder.parent ?? null), folder.id) ?? ""}
          data-drop-holds={folder.away ? "no" : "yes"}
          data-drop-line={lineTo(folder.parent ?? null).join("/")}
          className={`relative rounded-md ${over === folder.id ? "bg-accent-soft" : ""}${
            over === `${folder.id}:before`
              ? " before:absolute before:inset-x-0 before:-top-px before:h-0.5 before:rounded-full before:bg-accent"
              : ""
          }${
            over === `${folder.id}:after`
              ? " after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:rounded-full after:bg-accent"
              : ""
          }`}
        >
          <div
            className={`group/row flex items-center rounded-md ${
              acting === folder.id ? "bg-active" : ""
            }`}
            onContextMenu={(e) => {
              if (!onFolderMenu) return;
              e.preventDefault();
              onFolderMenu(folder, { x: e.clientX, y: e.clientY });
            }}
          >
            <Grip
              at={8 + depth * STEP}
              open={!closed}
              label={fill(closed ? "openFolder" : "closeFolder", shown)}
              controls={`holds-${folder.id}`}
              onPress={() => fold(folder.id)}
            >
              <span
                className={`flex items-center ${isRoot && keeper ? agentsPaint(stage, folder, look.hue) : folderPaint(folder)}`}
              >
                <FolderMark
                  folder={folder}
                  root={root}
                  className={theirs ? "h-[15px] w-[15px] opacity-50" : "h-[15px] w-[15px]"}
                />
              </span>
            </Grip>
            <button
              type="button"
              data-row={folder.id}
              tabIndex={stops(folder.id) ? 0 : -1}
              onFocus={() => setReached(folder.id)}
              onKeyDown={(e) => typed(e, { id: folder.id, kind: "folder", name: shown }, folder.id)}
              aria-keyshortcuts={shortcuts("folder")}
              onPointerDown={(e) => grab(e, folder.id, "folder")}
              onClick={tapped(() => onHere?.(folder.id))}
              aria-label={folderSaid(folder)}
              aria-current={here === folder.id ? "true" : undefined}
              className={`flex min-w-0 flex-1 items-center gap-1.5 py-1 pl-1.5 text-left text-[13px] ${
                theirs && here !== folder.id
                  ? "text-faint"
                  : here === folder.id
                    ? "text-ink"
                    : "text-soft"
              }`}
            >
              <span className="truncate">{shown}</span>
              {isRoot && !keeper && <PausedMark undrawn={AGENTS_FOLDER} />}
              <span className="ml-auto pr-1 text-[11.5px] text-faint opacity-0 transition-opacity group-hover/row:opacity-100 motion-reduce:transition-none">
                {folder.holds || ""}
              </span>
            </button>
          </div>
        </div>
        {!closed && (
          <span
            aria-hidden="true"
            className="absolute bottom-1 w-px bg-hair"
            style={{ left: `${SPINE + depth * STEP}px`, top: "26px" }}
          />
        )}
        {!closed && !(isRoot && gathering) && (
          <ul id={`holds-${folder.id}`}>
            {brought && !official(brought.by.plugin) && (
              <li
                className="py-0.5 pr-2 text-[11.5px] text-faint"
                style={{ paddingLeft: `${8 + (depth + 1) * STEP}px` }}
              >
                {fill("pluginSheetBy", brought.by.plugin.name)}
              </li>
            )}
            {given && (
              <PluginTreeRows
                rows={given.rows}
                folder={folder.id}
                depth={depth + 1}
                draw={{
                  ...homeDraw,
                  branch: (at, deep, rows) =>
                    veiled(at.id) ? null : branch(at, deep, { by: given.by, rows }),
                  dropOf,
                  onAdd: ({ command }, choice) =>
                    runAdd(given.by, command, choice, (why) => onTrouble?.(why)),
                }}
              />
            )}
            {rest()}
            {!agentsDrawn(under(folder.id), papers.folders, root).length &&
              !papersIn.length &&
              !standingIn(index, folder.id).some(holds) &&
              !given?.rows.length && (
                <li
                  className="py-0.5 text-[11.5px] text-faint italic"
                  style={{ paddingLeft: `${8 + (depth + 1) * STEP + ICON}px` }}
                >
                  {t("folderEmpty")}
                </li>
              )}
          </ul>
        )}
      </li>
    );
  };

  const folderSaid = (folder: Folded) => {
    const shown = folderShown(folder, papers.folders);
    if (lifted?.id === folder.id) return fill("liftedIs", shown);
    if (folder.id !== root) return shown;
    if (keeper) return agentsSaid(shown, stage);
    return paused ? fill("pluginWaitsRow", shown) : shown;
  };

  // With no folder yet, the page of the plugin that keeps it still has a row to open it.
  const unbornRow = () => (
    <TreeStandIn
      key={AGENTS}
      row={rowOf(AGENTS)}
      name={agentsNamed(look)}
      said={agentsSaid(agentsNamed(look), "unbrought")}
      glyph={agentsIcon(look)}
      glyphLook="h-[15px] w-[15px]"
      markLook="text-faint"
      look="text-faint"
      onOpen={() => onRoot?.("agents")}
      onMenu={onAgentsMenu}
      onWalk={(by) => walk(AGENTS, by)}
    />
  );

  const loose = papers.docs.filter(
    (one) =>
      !holds(one) &&
      !one.away &&
      !one.pageOf &&
      (one.folder === null || !papers.folders.some((at) => at.id === one.folder)),
  );
  const looseOpen = unfolded || opened.has("unfiled");

  const tree = (
    <ul aria-label={t("docs")} className="flex flex-col gap-px">
      {papers.folders.length === 0 && papers.docs.length === 0 && (
        <li className="px-2.5 py-2 text-[12.5px] text-faint">{t("noDocsYet")}</li>
      )}
      {lifted && (
        <li
          role="status"
          className="mx-1 mb-1 rounded-md bg-accent-soft px-2 py-1 text-[11.5px] text-accent"
        >
          {fill("liftedHint", lifted.name, shortcut("V"))}
        </li>
      )}
      {rowsShown.map(typeRow)}
      {drawnUnder(null).flatMap((folder) => [branch(folder, 0)])}
      {unborn && unbornRow()}

      <li className="relative">
        <div
          data-drop={LOOSE}
          data-drop-kind="folder"
          data-drop-holds="yes"
          className={`group/row mt-1 flex items-center rounded-md ${
            over === LOOSE ? "bg-accent-soft" : ""
          }`}
        >
          <Grip
            at={8}
            open={looseOpen}
            label={fill(looseOpen ? "closeFolder" : "openFolder", t("unfiled"))}
            controls="holds-unfiled"
            onPress={() => fold("unfiled")}
          >
            <Glyph name="inbox" className="h-[15px] w-[15px]" />
          </Grip>
          <button
            type="button"
            onContextMenu={(e) => {
              if (!onHereMenu) return;
              e.preventDefault();
              onHereMenu({ x: e.clientX, y: e.clientY });
            }}
            data-row="unfiled"
            tabIndex={stops("unfiled") ? 0 : -1}
            onFocus={() => setReached("unfiled")}
            onKeyDown={(e) => typed(e, { id: "unfiled", kind: "folder", name: t("unfiled") })}
            aria-keyshortcuts={shortcuts("folder")}
            onClick={() => onHere?.(undefined)}
            aria-label={t("unfiled")}
            aria-current={here === null ? "true" : undefined}
            className={`flex min-w-0 flex-1 items-center gap-1.5 py-1 pr-2 pl-1.5 text-left text-[13px] ${
              here === null ? "text-ink" : "text-faint"
            }`}
          >
            <span className="truncate">{t("unfiled")}</span>
            <span className="ml-auto text-[11.5px] opacity-0 transition-opacity group-hover/row:opacity-100 motion-reduce:transition-none">
              {loose.length || ""}
            </span>
          </button>
        </div>
        {looseOpen && (
          <span
            aria-hidden="true"
            className="absolute bottom-1 w-px bg-hair"
            style={{ left: `${SPINE}px`, top: "30px" }}
          />
        )}
        {looseOpen && <ul id="holds-unfiled">{loose.map((doc) => paper(doc, 1))}</ul>}
      </li>
    </ul>
  );

  const held = shelves.length + away.length;

  const kept = held > 0 && (
    <div className="mt-2">
      <button
        type="button"
        onClick={() => fold("away")}
        aria-expanded={opened.has("away")}
        aria-label={t("archived")}
        style={{ top: "var(--tisty-docs-head)" }}
        className="pinned-head sticky z-10 flex w-full items-center gap-1.5 bg-rail px-2.5 py-1 text-[11.5px] font-semibold tracking-[0.06em] text-faint uppercase"
      >
        <span
          aria-hidden
          className={`text-[9px] transition-transform ${opened.has("away") ? "" : "-rotate-90"}`}
        >
          ▼
        </span>
        {t("archived")}
        <span className="ml-auto text-[11.5px] font-normal">{held}</span>
      </button>
      {opened.has("away") && (
        <ul aria-label={t("archived")} className="flex flex-col gap-px">
          {shelves.map((folder) => branch(folder, 1))}
          {pathed()}
        </ul>
      )}
    </div>
  );

  return (
    <div ref={listed} data-tree="" className={carried ? "carrying select-none" : undefined}>
      {tree}
      {kept}
    </div>
  );
}
