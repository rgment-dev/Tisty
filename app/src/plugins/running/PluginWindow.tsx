import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useRef, useState } from "react";
import { onTold } from "../../api/events";
import { pluginAccountForget } from "../../api/pluginAccounts";
import { pluginGivenSiteForget } from "../../api/pluginGivenSites";
import {
  type Asked,
  type Card,
  type Kept,
  type Places,
  pluginDataClear,
  pluginForget,
  pluginGrant,
  pluginKept,
  pluginLookOwn,
  pluginPlaces,
  pluginRemove,
  pluginTurnOn,
} from "../../api/pluginKeeping";
import { pluginMirrorPause } from "../../api/pluginMirrors";
import { pluginPassingForget } from "../../api/pluginPassing";
import { pluginPlacedForget } from "../../api/pluginPlaces";
import {
  pluginScriptForget,
  pluginScriptPause,
  pluginScriptsRunning,
} from "../../api/pluginScripts";
import { pluginsResume } from "../../api/pluginStart";
import { pluginHistoryLetGo, pluginLinkedWithdraw, pluginSiteWithdraw } from "../../api/plugins";
import { PLUGIN_API_NEXT } from "../../featureFlags";
import { fill, perCount, t } from "../../locales";
import { leftUnsaved } from "../../saving";
import { sure } from "../../sure";
import PluginAccounts from "../../ui/PluginAccounts";
import PluginAlarms from "../../ui/PluginAlarms";
import PluginApproved from "../../ui/PluginApproved";
import PluginAsides from "../../ui/PluginAsides";
import PluginData from "../../ui/PluginData";
import PluginElsewhere from "../../ui/PluginElsewhere";
import PluginGivenSites from "../../ui/PluginGivenSites";
import PluginInstall from "../../ui/PluginInstall";
import PluginMirrorsKept from "../../ui/PluginMirrorsKept";
import PluginPassingKept from "../../ui/PluginPassingKept";
import PluginPermissions, { Allowing, type Pointed } from "../../ui/PluginPermissions";
import PluginPlaced from "../../ui/PluginPlaced";
import { useRemoving } from "../../ui/PluginRemoving";
import PluginScripts from "../../ui/PluginScripts";
import PluginSettings from "../../ui/PluginSettings";
import PluginSites from "../../ui/PluginSites";
import PluginStanding, { standsWell } from "../../ui/PluginStanding";
import PluginSystem from "../../ui/PluginSystem";
import PluginVersions from "../../ui/PluginVersions";
import { mild, risky, strong } from "../../ui/Rows";
import TitleBar from "../../ui/viewer/TitleBar";
import WindowChrome from "../../ui/WindowChrome";
import { Zone } from "../../ui/Zone";
import {
  FROM_WORD,
  leavingWith,
  leftOutNow,
  refusedAs,
  stoppedNow,
  troubleOf,
  turnedOffNow,
  turnOnWord,
  warningFor,
  withdrawnNow,
} from "../kept/keeping";
import { spokenAs } from "../kept/offered";

/** The permissions the scripts that other programs run need, and which of them stop without each. */
const RUN_WITH = new Map<string, "all" | "distro">([
  ["processes.keep", "all"],
  ["platform.wsl", "distro"],
]);

interface Note {
  readonly text: string;
  readonly bad: boolean;
}

interface Props {
  readonly id: string;
  readonly permission?: string | null;
  /** The one of its mirrors to open at. */
  readonly mirror?: string | null;
}

export default function PluginWindow({ id, permission, mirror }: Props) {
  const [kept, setKept] = useState<Kept | null>(null);
  const [places, setPlaces] = useState<Places | null>(null);
  const [answering, setAnswering] = useState<Card | null>(null);
  const [allowing, setAllowing] = useState<Asked | null>(null);
  const [note, setNote] = useState<Note | null>(null);
  const [working, setWorking] = useState(false);
  const [pointed, setPointed] = useState<Pointed | null>(permission ? { permission } : null);
  const [at, setAt] = useState(mirror ? { mirror } : null);

  const [settled, setSettled] = useState(false);
  const ready = useCallback(() => setSettled(true), []);

  const failed = useCallback(
    (problem: unknown) => setNote({ text: troubleOf(problem), bad: true }),
    [],
  );
  const looks = useRef(0);
  const look = useCallback(() => {
    looks.current += 1;
    const mine = looks.current;
    const last = () => mine === looks.current;
    pluginKept(id)
      .then((now) => last() && setKept(now))
      .catch((problem) => last() && failed(problem));
    pluginPlaces()
      .then(setPlaces)
      .catch(() => {});
  }, [id, failed]);
  useEffect(look, [look]);
  useEffect(() => {
    const heard = onTold("pluginsChanged", look);
    window.addEventListener("focus", look);
    return () => {
      window.removeEventListener("focus", look);
      void heard.then((off) => off()).catch(() => undefined);
    };
  }, [look]);

  // Closing is leaving the field too. Rust takes a setting only from a window still open, so the window waits for it.
  useEffect(() => {
    const closing = getCurrentWindow().onCloseRequested(async () => {
      (document.activeElement as HTMLElement | null)?.blur();
      await leftUnsaved();
    });
    return () => void closing.then((off) => off()).catch(() => undefined);
  }, []);

  useEffect(() => {
    const heard = onTold("pluginPermission", ({ payload }) =>
      setPointed(payload ? { permission: payload } : null),
    );
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, []);

  useEffect(() => {
    const heard = onTold("pluginAtMirror", ({ payload }) =>
      setAt(payload ? { mirror: payload } : null),
    );
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, []);

  const doing = <T,>(
    work: Promise<T>,
    said: string | ((came: T) => string) = t("settingsKept"),
  ) => {
    setWorking(true);
    void work
      .then((came) => setNote({ text: typeof said === "string" ? said : said(came), bad: false }))
      .catch(failed)
      .finally(() => {
        setWorking(false);
        look();
      });
  };

  const opened = kept?.package ? spokenAs(kept.package) : null;
  const name = opened?.name ?? kept?.row.name ?? "";

  const turn = (asked: Asked, on: boolean) => {
    if (!on) setPointed(null);
    const leaves = leavingWith(kept?.row.granted ?? [], [asked]).length > 0;
    const stops = RUN_WITH.get(asked.id);
    if (on && (warningFor(kept?.row.official ?? false, asked) || asked.chosen || leaves))
      setAllowing(asked);
    else if (!on && stops)
      void stopping(asked, stops).catch((problem) => {
        setWorking(false);
        failed(problem);
      });
    else doing(pluginGrant(id, asked.key, on, false));
  };
  const stopping = async (asked: Asked, which: "all" | "distro") => {
    setWorking(true);
    // What cannot be counted never keeps the permission.
    const going = await pluginScriptsRunning(id, which).catch(() => 0);
    const said = perCount("pluginScriptsStopSure", going, { name });
    const answers = { yes: t("pluginScriptsStop"), no: t("cancel") };
    if (going === 0 || (await sure(said, answers))) doing(pluginGrant(id, asked.key, false, false));
    else setWorking(false);
  };

  const answer = () => {
    setWorking(true);
    void pluginLookOwn(id)
      .then((looked) =>
        looked.kind === "card"
          ? setAnswering(looked)
          : setNote({ text: refusedAs(looked.code, looked.about), bad: true }),
      )
      .catch(failed)
      .finally(() => setWorking(false));
  };

  // Paused, what it asks for is all there is to see here, so it opens with it; once, or closing it would bring it back.
  const waits = kept?.paused != null;
  const shown = useRef(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only the first time it is known to wait
  useEffect(() => {
    if (!waits || shown.current) return;
    shown.current = true;
    answer();
  }, [waits]);

  const removing = useRemoving();
  const remove = async () => {
    const said = await removing.ask({ id, name, back: kept?.row.official ?? false });
    if (said) doing(pluginRemove(id, said.everywhere), fill("pluginRemoved", name));
  };

  return (
    <main className="tisty-own relative flex h-full flex-col bg-bg font-sans text-ink">
      <WindowChrome flush />
      <TitleBar title={name} under={t("pluginConfigureUnder")} />
      {kept && (
        <div data-plugin={id} className="scroller min-h-0 flex-1 overflow-y-auto px-4 py-3">
          <Header
            kept={kept}
            working={working}
            onAnswer={answer}
            onTurnOn={(leftOut) =>
              doing(leftOut ? pluginsResume() : pluginTurnOn(id), fill("pluginTurnedOn", name))
            }
          />
          <PluginSettings
            plugin={opened}
            places={places}
            working={working}
            onReady={ready}
            onSaved={() => setNote({ text: t("settingsKept"), bad: false })}
            onFailed={failed}
          />
          <PluginPermissions
            row={kept.row}
            places={places}
            working={working}
            pointed={settled ? pointed : null}
            onTurn={turn}
          />
          <PluginAlarms id={id} kept={kept} working={working} onFailed={failed} />
          <PluginApproved
            id={id}
            kept={kept}
            working={working}
            onTake={(pattern) =>
              doing(pluginLinkedWithdraw(id, pattern), fill("pluginApprovedTaken", name))
            }
          />
          <PluginSites
            id={id}
            kept={kept}
            working={working}
            onTake={(site) => doing(pluginSiteWithdraw(id, site), fill("pluginSitesTaken", site))}
          />
          {PLUGIN_API_NEXT && (
            <PluginScripts
              id={id}
              kept={kept}
              working={working}
              onPause={(script, paused) => doing(pluginScriptPause(id, script, paused))}
              onTake={(script) =>
                doing(pluginScriptForget(id, script), fill("pluginScriptTaken", script))
              }
            />
          )}
          {PLUGIN_API_NEXT && (
            <PluginPlaced
              id={id}
              kept={kept}
              working={working}
              onTake={(place) =>
                doing(pluginPlacedForget(id, place), fill("pluginApprovedTaken", name))
              }
            />
          )}
          {PLUGIN_API_NEXT && <PluginAsides id={id} from={kept} />}
          <PluginVersions
            id={id}
            kept={kept}
            working={working}
            onLetGo={(doc) => doing(pluginHistoryLetGo(id, doc), t("pluginVersionsGone"))}
          />
          {PLUGIN_API_NEXT && (
            <PluginMirrorsKept
              id={id}
              kept={kept}
              at={settled ? at : null}
              working={working}
              onRemoved={() => {
                setNote({ text: t("pluginMirrorsRemoved"), bad: false });
                look();
              }}
              onPlaced={look}
              onPause={(what, paused) =>
                doing(pluginMirrorPause(id, what, paused), (goes) => {
                  if (paused) return t("pluginMirrorsPaused");
                  return t(goes ? "pluginMirrorsGoing" : "pluginMirrorsStill");
                })
              }
            />
          )}
          {PLUGIN_API_NEXT && (
            <PluginGivenSites
              id={id}
              kept={kept}
              working={working}
              onTake={(site) =>
                doing(pluginGivenSiteForget(id, site), fill("pluginGivenSitesTaken", site))
              }
            />
          )}
          {PLUGIN_API_NEXT && (
            <PluginPassingKept
              id={id}
              kept={kept}
              working={working}
              onTake={(toward, place) =>
                doing(pluginPassingForget(id, toward, place), t("pluginPassingTaken"))
              }
            />
          )}
          {PLUGIN_API_NEXT && (
            <PluginAccounts
              id={id}
              kept={kept}
              working={working}
              onTake={(one) =>
                doing(pluginAccountForget(id, one.name), fill("pluginAccountsTaken", one.service))
              }
            />
          )}
          <PluginSystem id={id} from={kept} onFailed={failed} />
          <PluginData
            id={id}
            name={name}
            kept={kept}
            working={working}
            onClear={(part) => doing(pluginDataClear(id, part), fill("pluginDataCleared", name))}
          />
          <Zone>
            <div className="flex items-center gap-4 py-2.5">
              <span className="min-w-0 flex-1 text-[12.5px] leading-snug text-faint">
                {t("pluginRemoveWhy")}
              </span>
              <button
                type="button"
                onClick={() => void remove().catch(failed)}
                disabled={working}
                className={`shrink-0 ${risky}`}
              >
                {t("pluginRemove")}
              </button>
            </div>
          </Zone>
        </div>
      )}
      {note && (
        <p
          className={`m-0 shrink-0 px-4 py-1.5 text-[12.5px] ${note.bad ? "text-urgent" : "text-faint"}`}
          role={note.bad ? "alert" : "status"}
          data-note
        >
          {note.text}
        </p>
      )}
      {removing.dialog}
      {answering && (
        <PluginInstall
          card={answering}
          places={places}
          has={kept?.row.granted}
          waits={kept?.paused != null}
          onClose={() => {
            setAnswering(null);
            void pluginForget().catch(() => {});
          }}
          onInstalled={() => {
            setAnswering(null);
            setNote({ text: fill("pluginUpdated", name, answering.version), bad: false });
            look();
          }}
        />
      )}
      {allowing && kept && (
        <Allowing
          row={{ ...kept.row, name }}
          asked={allowing}
          places={places}
          onClose={() => setAllowing(null)}
          onAllow={(read, within) => {
            setAllowing(null);
            doing(pluginGrant(id, allowing.key, true, read, within));
          }}
        />
      )}
    </main>
  );
}

interface HeaderProps {
  readonly kept: Kept;
  readonly working: boolean;
  readonly onAnswer: () => void;
  readonly onTurnOn: (leftOut: boolean) => void;
}

function Header({ kept: { row, paused }, working, onAnswer, onTurnOn }: HeaderProps) {
  const leftOut = leftOutNow(row, paused);
  const well = standsWell(row, paused);
  return (
    <div className="flex items-start gap-3 pb-1.5">
      <span className="min-w-0 flex-1">
        <span className="block text-[12.5px] text-soft">
          {[
            fill("pluginVersion", row.version),
            ...(row.why === "unbacked" && !row.official
              ? []
              : [
                  t(row.official ? "pluginOfficial" : FROM_WORD[row.provenance]).replace(/\.$/, ""),
                ]),
            ...(well ? [t("pluginStandingReady")] : []),
          ].join(" · ")}
        </span>
        {!well && <PluginStanding row={row} paused={paused} />}
        <PluginElsewhere row={row} paused={paused} />
      </span>
      {paused && (
        <button type="button" onClick={onAnswer} disabled={working} className={strong}>
          {t("pluginPausedLook")}
        </button>
      )}
      {(stoppedNow(row, paused) || turnedOffNow(row, paused) || withdrawnNow(row) || leftOut) && (
        <button type="button" onClick={() => onTurnOn(leftOut)} disabled={working} className={mild}>
          {t(turnOnWord(row))}
        </button>
      )}
    </div>
  );
}
