import { useEffect } from "react";
import { movedOnceSure } from "./agentsMoving";
import { folderShown, inAgents } from "./agentsSync";
import { docPlace } from "./api/documents";
import { brainGroups } from "./brainGroups";
import { chosenWidth, railed, useAccompanied, useBreadth, useCompanionRoom } from "./breadth";
import { docAway, docFile, type Filed, folderFile } from "./core";
import { DeskActsProvider, DeskProvider, deskOf, useDeskActsHeld } from "./desk";
import { deleteKey, hereChoices, NEW_DOC_KEY, newDocAt } from "./docMenus";
import { useFilled, useFocused } from "./focusing";
import { destinations } from "./folders";
import { cameFrom } from "./guide/help";
import { fill, t } from "./locales";
import { useAgentsWork } from "./plugins/calls/agents/agentsWork";
import { finderOf } from "./plugins/calls/documents/finding";
import PluginHost from "./plugins/PluginHost";
import { seeWent } from "./plugins/running/went";
import { seeAgentsWork } from "./plugins/seeingAgentsWork";
import { saidPlainly } from "./refusal";
import { communityPlugins, landedOn, SECTIONS } from "./settingsRows";
import { useTongue } from "./speaking";
import AgentsDropping from "./ui/AgentsDropping";
import AgentsKeeper from "./ui/AgentsKeeper";
import { WEEK } from "./ui/Ahead";
import Calendars from "./ui/Calendars";
import Companion from "./ui/Companion";
import CornerStack from "./ui/CornerStack";
import DropUndo from "./ui/DropUndo";
import { FocusSaid } from "./ui/Focusing";
import FolderDropping from "./ui/FolderDropping";
import HelpKey from "./ui/HelpKey";
import KeepingMenu from "./ui/KeepingMenu";
import Layers from "./ui/Layers";
import LinkQuestions from "./ui/LinkQuestions";
import Margins from "./ui/Margins";
import NewDocKey from "./ui/NewDocKey";
import News from "./ui/News";
import Palette from "./ui/Palette";
import Sidebar from "./ui/Sidebar";
import type { LibraryActs } from "./ui/SideLibrary";
import Spine from "./ui/Spine";
import Stage from "./ui/Stage";
import Trash from "./ui/Trash";
import { useOffered } from "./ui/useOffered";
import WindowChrome from "./ui/WindowChrome";
import { TextSizeKeys } from "./ui/wholeKeys";
import { useWindow } from "./windowing";

const SIDE_COLUMN = "calc(var(--tisty-side-live,var(--tisty-side)) + var(--look-gap))";
const TURN_ROOM = 12;

// Words are read from the language at hand, not from props, so memoized drawing is drawn anew when it changes.
export default function App() {
  const held = useWindow();
  const tongue = useTongue();
  // Asked before the plugins load, so nothing of one the person turned off shows for a moment.
  useEffect(() => {
    void seeWent();
    void seeAgentsWork();
  }, []);
  return <Drawn key={tongue} held={held} />;
}

function Drawn({ held }: { held: ReturnType<typeof useWindow> }) {
  const kept = useBreadth();
  const focused = useFocused();
  const filled = useFilled();
  const { data, error, companion } = held;
  useAccompanied(companion !== null && !focused);
  const taken = useCompanionRoom();
  const shown = data ? deskOf(held, data) : null;
  const acting = useDeskActsHeld(held, shown);
  const agentsWork = useAgentsWork();
  const offered = useOffered(shown?.ready ?? null);
  if (!data || !shown) {
    return (
      <div className="grid h-full font-sans" style={{ gridTemplateColumns: "1fr" }}>
        <WindowChrome />
        {error && <p className="mt-16 px-6 text-center text-[11.5px] text-urgent">{error}</p>}
      </div>
    );
  }
  const desk = shown;
  const findAsked = finderOf(desk);
  const {
    papers,
    chosen,
    here,
    makesIn,
    menu,
    hands,
    setHere,
    setChosen,
    setSelected,
    setError,
    setMenu,
    papersChanged,
    hangIt,
    folderMenu,
    docMenu,
    hereMenu,
    rowMenu,
    agentsMenu,
    pluginViewMenu,
    listMenu,
    papered,
    lane,
    aside,
    beside,
    stripShown,
    query,
    setQuery,
    choose,
    toRow,
  } = desk;
  const side = chosenWidth(railed(kept, chosen.named === "keeping"));
  const columns = focused
    ? { gridTemplateColumns: "minmax(0,1fr)" }
    : taken > 0
      ? { gridTemplateColumns: `${SIDE_COLUMN} minmax(0,1fr) ${taken}px` }
      : undefined;
  const standing = papers.folders.find((one) => one.id === makesIn);
  // One at a time, so each lands against what the one before it left.
  const eachOf = (docs: Filed[], one: (doc: Filed) => Promise<unknown>) =>
    docs
      .reduce<Promise<unknown>>((before, doc) => before.then(() => one(doc)), Promise.resolve())
      .catch((e) => setError(saidPlainly(e)))
      .finally(papersChanged);
  const movingTo = (docs: Filed[], intoAgents: boolean, letGo?: () => void) =>
    destinations(
      papers.folders,
      "",
      (folder) => {
        letGo?.();
        return eachOf(docs, (doc) =>
          movedOnceSure("doc", doc.id, folder, () => docFile(doc.id, folder)),
        );
      },
      undefined,
      intoAgents,
    );
  // Only an agent's own files move about inside Agents, and the core is the one to tell them.
  const withMoves = (docs: Filed[], open: (intoAgents: boolean) => void) => {
    if (!docs.every((one) => inAgents(one.folder, papers.folders))) return open(false);
    void Promise.all(docs.map((one) => docPlace(one.file)))
      .then(
        (told) => told.every((one) => one.agentsFile),
        () => false,
      )
      .then(open);
  };
  const awayDocs = (docs: Filed[]) => eachOf(docs, (doc) => docAway(doc.id, true));
  const newAt = newDocAt(makesIn, papers);
  const newIn = newAt ? standing : undefined;
  const acts: LibraryActs = {
    newDoc: () => hands.newDoc(newAt),
    newTitle: `${fill(
      "newDocIn",
      newIn ? folderShown(newIn, papers.folders) : t("unfiled"),
    )} · ${NEW_DOC_KEY}`,
    dropDocs: (docs) => (docs.length === 1 ? desk.dropDoc(docs[0]) : desk.dropDocs(docs)),
    dropFolder: desk.dropFolder,
    rename: desk.setRenaming,
    moveDocs: (docs, at) =>
      withMoves(docs, (into) =>
        setMenu({ at, label: t("moveHere"), choices: movingTo(docs, into) }),
      ),
    awayDocs,
    pickedMenu: (docs, at, letGo) =>
      withMoves(docs, (into) =>
        setMenu({
          at,
          label: fill("pickedMany", String(docs.length)),
          choices: [
            {
              key: "move",
              icon: "⇢",
              label: t("moveTo"),
              into: { label: t("moveHere"), choices: movingTo(docs, into, letGo) },
            },
            {
              key: "away",
              icon: "▣",
              label: t("putAway"),
              apart: true,
              onPick: () => {
                letGo();
                void awayDocs(docs);
              },
            },
            {
              key: "drop",
              icon: "✕",
              label: t("deleteIt"),
              keys: deleteKey(),
              danger: true,
              onPick: () => {
                letGo();
                acts.dropDocs(docs);
              },
            },
            { key: "letGo", icon: "○", label: t("pickedLetGo"), apart: true, onPick: letGo },
          ],
        }),
      ),
  };

  return (
    <DeskProvider value={desk}>
      <DeskActsProvider value={acting}>
        <div
          data-shell=""
          data-focused={focused ? "" : undefined}
          className={`grid h-full font-sans transition-[grid-template-columns] duration-200 ease-out [grid-template-columns:calc(var(--tisty-side-live,var(--tisty-side))_+_var(--look-gap))_minmax(0,1fr)] [--tisty-side:304px] motion-reduce:transition-none min-[1440px]:[--tisty-side:316px] [html[data-resizing]_&]:transition-none ${focused ? "[&>[data-companion]]:hidden [&>aside]:hidden" : ""}`}
          style={
            side === null
              ? columns
              : ({ "--tisty-side": `${side}px`, ...columns } as React.CSSProperties)
          }
        >
          {!filled && <WindowChrome />}
          <FocusSaid />

          <CornerStack>
            <Layers parcels={desk.parcels.shown} />
            <News onExplore={() => setChosen(communityPlugins())} />
            <AgentsKeeper />
            {agentsWork && <AgentsDropping />}
            <PluginHost
              onOpen={findAsked}
              onFolder={desk.toFolder}
              onSettings={(section) => choose(landedOn(SECTIONS[section]))}
              onView={(plugin, view, beside) =>
                beside
                  ? desk.accompany({ plugin, view })
                  : choose({ named: "plugin", plugin, view })
              }
              groups={() => brainGroups(papers.folders, data.every ?? data.lists)}
            />
          </CornerStack>
          <FolderDropping folders={papers.folders} />
          <DropUndo />
          <Trash onChanged={papersChanged} onTrouble={setError} />
          <NewDocKey onNew={acts.newDoc} />
          <KeepingMenu onOpen={() => choose({ named: "keeping" })} />
          <TextSizeKeys />
          <Calendars />
          <HelpKey
            onHelp={(topic) => choose({ named: "help", topic, from: cameFrom(chosen) })}
            onShortcuts={() =>
              choose({ named: "help", article: t("helpSlugShortcuts"), from: cameFrom(chosen) })
            }
          />
          <Palette />

          <Sidebar
            lists={data.lists}
            tags={data.tags}
            papers={papers}
            counts={data.counts}
            chosen={chosen}
            waiting={offered ? offered.version || t("updateWaiting") : undefined}
            tried={desk.offering?.why === "knocked"}
            here={here}
            acting={menu?.on ?? null}
            onHere={(folder) => {
              setHere(folder ?? null);
              setChosen({ named: "docs" });
            }}
            onMove={(folder, parent, before) =>
              movedOnceSure("folder", folder, parent, () =>
                folderFile(folder, parent, before).then(papersChanged),
              ).catch((e) => setError(saidPlainly(e)))
            }
            onFile={(doc, folder, before) =>
              movedOnceSure("doc", doc, folder, () =>
                docFile(doc, folder, before).then(papersChanged),
              ).catch((e) => setError(saidPlainly(e)))
            }
            onPage={(doc, pageOf) => hangIt(doc, pageOf)}
            onRow={toRow}
            onRowMenu={rowMenu}
            onAgentsMenu={agentsMenu}
            onRoot={desk.toFolder}
            onPluginViewMenu={pluginViewMenu}
            onFolderMenu={folderMenu}
            onDocMenu={docMenu}
            onHereMenu={hereMenu}
            onListMenu={listMenu}
            room={desk.room}
            acts={acts}
            onDocsMenu={(at) =>
              setMenu({
                at,
                label: t("docsActions"),
                choices: hereChoices(hands, makesIn),
              })
            }
            onChoose={choose}
            query={query}
            onSearch={(asked) => {
              if (chosen.named !== "search") choose({ named: "search" });
              setQuery(asked);
            }}
            onSync={() => held.carries.current?.now()}
            onTrouble={setError}
            finder={desk.settingsDesk}
          />

          <div
            data-pane=""
            style={
              taken > 0
                ? ({ "--turn-right": `${taken + TURN_ROOM}px` } as React.CSSProperties)
                : undefined
            }
            className={`@container flex min-w-0 flex-col overflow-hidden ${papered ? "bg-desk" : "bg-bg"}`}
          >
            <div className="relative flex min-h-0 w-full min-w-0 flex-1 overflow-hidden">
              <div
                className={`grid min-h-0 min-w-0 flex-1 grid-rows-[minmax(0,1fr)] overflow-hidden motion-safe:transition-[padding] motion-safe:duration-150 ${lane} ${beside && taken > 0 ? "@max-[883px]:invisible" : ""}`}
              >
                <Stage />
              </div>

              <Margins />
            </div>

            {aside && !beside && (
              <div className={stripShown}>
                <Spine
                  coming={data.ahead ?? []}
                  routines={data.routines ?? []}
                  days={WEEK}
                  onOpen={(id) => setSelected(id)}
                />
              </div>
            )}
          </div>
          <Companion />
          <LinkQuestions />
        </div>
      </DeskActsProvider>
    </DeskProvider>
  );
}
