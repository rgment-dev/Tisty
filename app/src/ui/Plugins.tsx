import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useRef, useState } from "react";
import { onTold } from "../api/events";
import { pluginDrawerChoose } from "../api/pluginDrawers";
import {
  type Ahead,
  type Away,
  directoryInstall,
  directoryRefresh,
  type Looked as Judged,
  type Listed,
  type Card as Looked,
  type PausedUpdate,
  type Places,
  pluginConfigure,
  pluginDrawsMermaid,
  pluginForget,
  pluginLook,
  pluginLookOwn,
  pluginPlaces,
  pluginRemove,
  pluginsAhead,
  pluginsAway,
  pluginsCommunity,
  pluginsListed,
  pluginsPaused,
  pluginTurnOff,
  pluginTurnOn,
  type Row,
} from "../api/pluginKeeping";
import { pluginScripts, pluginScriptsOff, type ScriptSeen } from "../api/pluginScripts";
import { pluginsResume } from "../api/pluginStart";
import { COMMUNITY_PLUGINS, PLUGIN_API_NEXT } from "../featureFlags";
import { fill, locale, t } from "../locales";
import BlockDrawers from "../plugins/calls/blocks/BlockDrawers";
import MermaidPicker from "../plugins/calls/blocks/MermaidPicker";
import { isOn, isOwn, refusedAs, safeWhy, saidOf, troubleOf } from "../plugins/kept/keeping";
import { useHosted } from "../plugins/kept/opened";
import { letGo, reopened } from "../plugins/running/health";
import { NOTHING_NEW, nothingToTell, updated } from "../plugins/running/updating";
import { seeAgentsWork } from "../plugins/seeingAgentsWork";
import { settingAt } from "../settingsRows";
import { sure } from "../sure";
import type { Word } from "./Card";
import Modal from "./Modal";
import PluginAsides from "./PluginAsides";
import { CommunityCards, OfficialCards } from "./PluginCards";
import PluginEarlier from "./PluginEarlier";
import PluginExplorer from "./PluginExplorer";
import PluginInstall from "./PluginInstall";
import PluginMirrorsStuck from "./PluginMirrorsStuck";
import { useRemoving } from "./PluginRemoving";
import { AuthorsGuide } from "./PluginsInvite";
import PluginsLeft from "./PluginsLeft";
import { Feedback, Heeded, Note, NoteButton } from "./RowNotes";
import { Band, Knob, Line, mild, strong } from "./Rows";
import StillAsking from "./StillAsking";

interface Props {
  tell: (word?: Word) => void;
  fail: (word?: Word) => void;
}

type PluginCard = "plugins" | "pluginsAdd" | "pluginsCommunity";

/** Under whose cards something is said: Tisty's own, or the community's. */
const besides = (official: boolean): PluginCard => (official ? "plugins" : "pluginsAdd");

interface Refusal {
  code: string;
  about: string | null;
  /** The version that stays, when it was to take its place. */
  keeps?: string;
}

export default function Plugins({ tell, fail }: Props) {
  const [listed, setListed] = useState<Listed | null>(null);
  const [lost, setLost] = useState(false);
  const [away, setAway] = useState<Away[]>([]);
  const [paused, setPaused] = useState<PausedUpdate[]>([]);
  const [ahead, setAhead] = useState<Ahead[]>([]);
  const [places, setPlaces] = useState<Places | null>(null);
  const [card, setCard] = useState<Looked | null>(null);
  const [exploring, setExploring] = useState(false);
  const [refused, setRefused] = useState<Refusal | null>(null);
  const [working, setWorking] = useState(false);
  const [bringing, setBringing] = useState<string | null>(null);
  const [renewing, setRenewing] = useState(false);

  // Answers may come back in another order than they were asked in: only the last one asked for is shown.
  const turn = useRef(0);
  const look = useCallback(() => {
    turn.current += 1;
    const mine = turn.current;
    const last =
      <T,>(then: (answer: T) => void) =>
      (answer: T) => {
        if (mine === turn.current) then(answer);
      };
    setLost(false);
    pluginsListed()
      .then(last(setListed))
      .catch(
        last((problem) => {
          setLost(true);
          const again = () => {
            fail();
            look();
          };
          fail({ card: "plugins", text: troubleOf(problem), again });
        }),
      );
    pluginPlaces()
      .then(last(setPlaces))
      .catch(() => {});
    pluginsAway()
      .then(last((all) => setAway(all ?? [])))
      .catch(last(() => setAway([])));
    pluginsPaused()
      .then(last((all) => setPaused(all ?? [])))
      .catch(last(() => setPaused([])));
    pluginsAhead()
      .then(last((all) => setAhead(all ?? [])))
      .catch(last(() => setAhead([])));
  }, [fail]);
  const opened = useHosted().plugins;
  const openIds = opened.map((one) => one.id).join();
  // biome-ignore lint/correctness/useExhaustiveDependencies: what opens or closes from elsewhere in this window tells nobody
  useEffect(() => {
    look();
    return () => {
      turn.current += 1;
    };
  }, [look, openIds]);
  useEffect(() => {
    const heard = onTold("pluginsChanged", look);
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, [look]);

  // The button that brought one back is gone once it is back, and the keyboard goes on from its card.
  const brought = useRef<string | null>(null);
  useEffect(() => {
    const back = listed?.plugins.find((row) => row.id === brought.current);
    if (working || card || !back || !isOn(back, null)) return;
    brought.current = null;
    if (document.activeElement !== document.body) return;
    const at = `[data-plugin="${back.id}"] button`;
    document.querySelector<HTMLElement>(at)?.focus();
  }, [working, card, listed]);

  // An open plugin goes by its own name in the language Tisty speaks; one that is not open, by its record's.
  const spoken = (row: Row): Row => ({
    ...row,
    name: opened.find((one) => one.id === row.id)?.name ?? row.name,
  });

  const done = (card: PluginCard, work: Promise<unknown>, said?: string): Promise<void> => {
    setWorking(true);
    return work
      .then(() => tell(said ? { card, text: said } : { card, text: t("settingsKept") }))
      .catch((problem) => fail({ card, text: troubleOf(problem) }))
      .finally(() => {
        setWorking(false);
        look();
      });
  };
  const doing = (...all: Parameters<typeof done>) => void done(...all);

  const install = async (from: "folder" | "zip") => {
    const at = await open(
      from === "folder"
        ? { directory: true }
        : { multiple: false, filters: [{ name: "Zip", extensions: ["zip"] }] },
    );
    if (typeof at !== "string") return;
    setWorking(true);
    pluginLook(at)
      .then((looked) => taken(looked))
      .catch((problem) => fail({ card: "pluginsAdd", text: troubleOf(problem) }))
      .finally(() => setWorking(false));
  };

  const taken = (looked: Judged, keeps?: string) => {
    if (looked.kind !== "card") return setRefused({ ...looked, keeps });
    if (!(looked.replaces && nothingToTell(looked))) return setCard(looked);
    const said = fill("pluginUpdated", saidOf(looked, "name"), looked.version);
    return done(besides(looked.official), updated(looked, NOTHING_NEW), said);
  };

  const looking = (look: Promise<Judged>, official: boolean, keeps?: string) => {
    setWorking(true);
    look
      .then((looked) => taken(looked, keeps))
      .catch((problem) => fail({ card: besides(official), text: troubleOf(problem) }))
      .finally(() => setWorking(false));
  };
  const update = (row: Row) => {
    if (paused.some((one) => one.id === row.id))
      return looking(pluginLookOwn(row.id), isOwn(row), row.version);
    setBringing(row.id);
    looking(
      directoryInstall(row.id).finally(() => setBringing(null)),
      isOwn(row),
      row.version,
    );
  };

  // The only time this page asks the network without a plugin named: when the person presses it.
  const renew = () => {
    setWorking(true);
    setRenewing(true);
    directoryRefresh()
      .then(async (shelf) => {
        if (shelf.paused?.length) await reopened();
        const newer = (await pluginsAhead()) ?? [];
        const names = rows.filter((row) => newer.some((one) => one.id === row.id));
        const said = names.length
          ? fill("pluginsNewer", names.map((row) => row.name).join(" · "))
          : t(shelf.standing === "ready" ? "pluginsUpToDate" : "pluginsUnpublished");
        const stopped = shelf.paused?.length && fill("explorerPaused", shelf.paused.join(" · "));
        tell({ card: "pluginsAdd", text: stopped ? `${said} ${stopped}` : said });
      })
      .catch((problem) => fail({ card: "pluginsAdd", text: troubleOf(problem) }))
      .finally(() => {
        setWorking(false);
        setRenewing(false);
        look();
      });
  };

  const resume = (said: string) => doing("pluginsAdd", pluginsResume().then(reopened), said);

  // Turned off, their frames stop here and now; turned on, the ones installed open without a restart.
  const allow = async (on: boolean) => {
    const stopped = await pluginsCommunity(on);
    if (on) return reopened();
    for (const id of stopped) letGo(id);
    // One of them may have kept the folder of the agents, open or not.
    void seeAgentsWork();
  };

  const configure = (row: Row, permission?: string) =>
    void pluginConfigure(row.id, permission).catch((problem) =>
      fail({ card: besides(isOwn(row)), text: troubleOf(problem) }),
    );

  const stop = (id: string) =>
    pluginTurnOff(id)
      .then(() => letGo(id))
      .then(reopened);
  const goOn = async ({ id, name }: Row) => {
    if (!PLUGIN_API_NEXT) return;
    const all = (await pluginScripts(id)) ?? [];
    // What keeps one from running now may end later. One they paused goes on only when they say so.
    const goes = ({ state }: ScriptSeen) => state !== "paused" && state !== "unreadable";
    const going = all.filter((one) => one.allowed && goes(one)).length;
    if (going === 0) return;
    const said = fill(
      going === 1 ? "pluginScriptGoesOn" : "pluginScriptsGoOn",
      name,
      String(going),
    );
    if (await sure(said, { yes: t("pluginScriptsStop"), no: t("pluginScriptsLeave") }))
      await pluginScriptsOff(id);
  };
  const turned = (row: Row, on: boolean) => {
    if (on) brought.current = row.id;
    const start = () => (row.failed ? pluginsResume() : pluginTurnOn(row.id)).then(reopened);
    doing(besides(isOwn(row)), on ? start() : stop(row.id).then(() => goOn(row)));
  };
  const removing = useRemoving();
  const remove = async (row: Row) => {
    const said = await removing.ask({ id: row.id, name: row.name, back: isOwn(row) });
    if (!said) return;
    letGo(row.id);
    const removed = pluginRemove(row.id, said.everywhere).then(reopened);
    doing(besides(isOwn(row)), removed, fill("pluginRemoved", row.name));
  };

  const asking = !listed && !lost && <StillAsking again={look} />;
  const community = listed?.community ?? false;
  const rows = (listed?.plugins ?? [])
    .map(spoken)
    .sort((one, other) => one.name.localeCompare(other.name, locale()));
  const own = rows.filter(isOwn);
  const theirs = rows.filter((row) => !isOwn(row));
  const running = (row: Row) => isOn(row, paused.find((one) => one.id === row.id) ?? null);
  const replaced = card?.replaces ? rows.find((one) => one.id === card.id) : undefined;
  const each = {
    paused,
    ahead,
    bringing,
    working,
    onTurn: turned,
    onConfigure: configure,
    onRemove: (row: Row) =>
      void remove(row).catch((problem) =>
        fail({ card: besides(isOwn(row)), text: troubleOf(problem) }),
      ),
    onUpdate: update,
  };
  // What a plugin may do is asked here, so a plugin's theme never dresses this page or its dialogs.
  return (
    <div className="tisty-own contents" data-testid="plugins-own">
      {exploring && (
        <PluginExplorer
          waits={card !== null}
          onClose={() => {
            setExploring(false);
            look();
          }}
          onPaused={() =>
            void reopened()
              .catch(() => undefined)
              .finally(look)
          }
          onCard={setCard}
        />
      )}
      {card && (
        <PluginInstall
          card={card}
          places={places}
          has={replaced?.granted}
          over={replaced?.name}
          waits={paused.some((one) => one.id === card.id)}
          onClose={() => {
            setCard(null);
            void pluginForget().catch(() => {});
          }}
          onInstalled={(name) => {
            setCard(null);
            setExploring(false);
            const said = card.replaces
              ? fill("pluginUpdated", name, card.version)
              : fill("pluginInstalled", name);
            doing(besides(card.official), reopened(), said);
          }}
        />
      )}
      {removing.dialog}
      {refused && (
        <Modal
          title={t(refused.keeps ? "pluginUpdateRefusedTitle" : "pluginRefusedTitle")}
          onClose={() => setRefused(null)}
        >
          <p className="text-[13px] leading-relaxed">{refusedAs(refused.code, refused.about)}</p>
          {refused.keeps && (
            <p className="mt-2 text-[13px] leading-relaxed text-soft">
              {fill("pluginUpdateKeeps", refused.keeps)}
            </p>
          )}
          <div className="mt-5 flex justify-end">
            <button type="button" onClick={() => setRefused(null)} className={strong}>
              {t("close")}
            </button>
          </div>
        </Modal>
      )}

      {listed?.safe && (
        <div role="status" className="my-4">
          <Note
            kind="warn"
            title={t(listed.safe.all ? "pluginsHeld" : "pluginsSafe")}
            act={
              <NoteButton
                label={t("pluginsResume")}
                onPress={() =>
                  resume(t(listed.safe?.all ? "pluginsHeldResumed" : "pluginsResumed"))
                }
                disabled={working}
              />
            }
          >
            {safeWhy(listed.safe)}
          </Note>
        </div>
      )}
      {PLUGIN_API_NEXT && <PluginMirrorsStuck />}
      {(COMMUNITY_PLUGINS || theirs.length > 0) && (
        <section aria-label={t("pluginsFromCommunity")}>
          <Band
            label={t("pluginsFromCommunity")}
            tag={
              community &&
              theirs.length > 0 &&
              fill("pluginsCount", String(theirs.filter(running).length), String(theirs.length))
            }
          />
          {COMMUNITY_PLUGINS && (
            <div className="border-t border-hair">
              <Line
                row="pluginsCommunity"
                why={listed && t(community ? "pluginsCommunityWhy" : "pluginsCommunityOff")}
                which="pluginsCommunity"
              >
                {listed ? (
                  <Knob
                    on={community}
                    label={t("pluginsCommunity")}
                    disabled={working}
                    onPress={() => doing("pluginsCommunity", allow(!community))}
                  />
                ) : (
                  asking
                )}
              </Line>
            </div>
          )}
          {COMMUNITY_PLUGINS && listed && (
            <Adding
              community={community}
              disabled={working}
              onExplore={() => setExploring(true)}
              onInstall={(from) => void install(from)}
              onTrouble={(text) => fail(text ? { card: "pluginsAdd", text } : undefined)}
            />
          )}
          <div className="mt-3.5 empty:hidden">
            {listed && community && theirs.length === 0 && (
              <p className="ml-1 text-[12.5px] text-faint">{t("pluginsNone")}</p>
            )}
            <CommunityCards rows={theirs} community={community} {...each} />
          </div>
        </section>
      )}
      <section
        {...settingAt("pluginsOfficial")}
        aria-label={t("pluginsOfficial")}
        className="mt-10"
      >
        <Band label={t("pluginsOfficial")} />
        <p className="-mt-1 mb-3 ml-1 text-[12.5px] leading-snug text-faint">
          {t("pluginsOfficialWhy")}
        </p>
        {asking}
        <OfficialCards
          rows={own}
          away={listed ? away : []}
          {...each}
          onInstall={(one) => {
            brought.current = one.id;
            looking(pluginLookOwn(one.id), true);
          }}
        />
        {!COMMUNITY_PLUGINS && listed && (
          <Renewing disabled={working} busy={renewing} onRenew={renew} />
        )}
        <Heeded row="pluginsOfficial" />
        <Feedback which="plugins" />
      </section>
      {PLUGIN_API_NEXT && <PluginAsides id={null} from={listed} />}
      <MermaidPicker
        plugins={opened}
        working={working}
        onPick={(id) => doing("plugins", pluginDrawsMermaid(id).then(reopened))}
      />
      {PLUGIN_API_NEXT && (
        <BlockDrawers
          plugins={opened}
          working={working}
          onPick={(language, id) =>
            doing("plugins", pluginDrawerChoose(language, id).then(reopened))
          }
        />
      )}
      {PLUGIN_API_NEXT && <PluginEarlier />}
      <PluginsLeft from={listed} />
    </div>
  );
}

interface RenewingProps {
  readonly disabled: boolean;
  readonly busy: boolean;
  readonly onRenew: () => void;
}

// Where the community is closed there is nothing to explore: only newer versions of Tisty's own to look for.
function Renewing({ disabled, busy, onRenew }: RenewingProps) {
  return (
    <div data-renewing="" className="mt-3">
      <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        <button
          type="button"
          onClick={onRenew}
          disabled={disabled}
          aria-busy={busy}
          className={mild}
        >
          {t(busy ? "lookingNow" : "pluginsRenew")}
        </button>
        <span className="text-[12.5px] text-faint">{t("pluginsRenewWhy")}</span>
      </div>
      <Feedback which="pluginsAdd" />
    </div>
  );
}

interface AddingProps {
  /** While it is off only Tisty's own are there to explore, and nothing is installed from a file. */
  readonly community: boolean;
  readonly disabled: boolean;
  readonly onExplore: () => void;
  readonly onInstall: (from: "folder" | "zip") => void;
  readonly onTrouble: (text?: string) => void;
}

function Adding({ community, disabled, onExplore, onInstall, onTrouble }: AddingProps) {
  return (
    <div data-adding="" className="mt-3">
      <div className="flex flex-wrap items-center gap-2">
        <button
          type="button"
          onClick={onExplore}
          disabled={disabled}
          title={t("pluginsExploreWhy")}
          className={community ? strong : mild}
        >
          {t("pluginsExplore")}
        </button>
        {community && (
          <>
            <button
              type="button"
              onClick={() => onInstall("zip")}
              disabled={disabled}
              className={mild}
            >
              {t("pluginsInstallZip")}
            </button>
            <span className="ml-1 text-[12.5px] text-faint">
              {t("pluginsMaking")}{" "}
              <button
                type="button"
                onClick={() => onInstall("folder")}
                disabled={disabled}
                title={t("pluginsInstallWhy")}
                className="rounded-md text-accent hover:underline disabled:text-faint disabled:no-underline"
              >
                {t("pluginsInstall")}
              </button>{" "}
              · <AuthorsGuide said={t("pluginsAuthors")} onTrouble={onTrouble} />
            </span>
          </>
        )}
      </div>
      <Feedback which="pluginsAdd" />
    </div>
  );
}
