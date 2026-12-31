import { useCallback, useEffect, useRef, useState } from "react";
import {
  type Card,
  directoryAbout,
  directoryInstall,
  directoryOpen,
  directoryRefresh,
  pluginLookOwn,
  type Shelf,
  type Shelved,
} from "../api/pluginKeeping";
import { fill, t, type Word } from "../locales";
import { CLASS_WORD, canOf, refusedAs, troubleOf } from "../plugins/kept/keeping";
import { filedUnder, NOTHING_SOUGHT, shelvedFor } from "../plugins/running/sifting";
import { dateSaid, stamp } from "../spreadDays";
import Modal from "./Modal";
import PluginMark from "./PluginMark";
import PluginSift from "./PluginSift";
import { AuthorsGuide } from "./PluginsInvite";
import { Note } from "./RowNotes";
import { mild, off, strong } from "./Rows";
import { searchField } from "./searchField";

interface Props {
  /** What it brought is being answered: it waits unseen, to go on where it was if that is cancelled. */
  waits: boolean;
  onClose: () => void;
  onCard: (card: Card) => void;
  onPaused: () => void;
}

const STANDING: Partial<Record<Shelf["standing"], Word>> = {
  empty: "explorerEmpty",
  noDirectory: "explorerNoDirectory",
};

const REFRESHED: Partial<Record<Shelf["standing"], Word>> = {
  ready: "explorerRefreshed",
  noDirectory: "explorerStillNoDirectory",
  unpublished: "pluginsUnpublished",
};

const TONE: Record<Shelved["permissions"][number]["class"], string> = {
  minimal: "text-faint",
  medium: "text-soft",
  risky: "text-hue-amber",
  critical: "text-urgent",
};

/** Whether plugins of other people are in sight; until the directory is read there is nothing to say of them. */
const peopled = ({ standing, community, entries }: Shelf): boolean =>
  standing !== "ready" || (community && entries.some((one) => !one.official));

export default function PluginExplorer({ waits, onClose, onCard, onPaused }: Props) {
  const [shelf, setShelf] = useState<Shelf | null>(null);
  const [sought, setSought] = useState(NOTHING_SOUGHT);
  const [chosen, setChosen] = useState<Shelved | null>(null);
  const [busy, setBusy] = useState(false);
  const [bringing, setBringing] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const [refreshed, setRefreshed] = useState<Word>();

  useEffect(() => {
    directoryOpen()
      .then(setShelf)
      .catch((problem) => setTrouble(troubleOf(problem)));
  }, []);

  const search = useRef<HTMLInputElement>(null);
  const renew = useRef<HTMLButtonElement>(null);
  const standing = shelf?.standing;
  useEffect(() => {
    if (standing && !chosen) (standing === "ready" ? search : renew).current?.focus();
  }, [standing, chosen]);

  const refresh = () => {
    setBusy(true);
    setTrouble(undefined);
    setRefreshed(undefined);
    directoryRefresh()
      .then((next) => {
        setShelf(next);
        setRefreshed(REFRESHED[next.standing]);
        if (next.paused?.length) onPaused();
      })
      .catch((problem) => setTrouble(troubleOf(problem)))
      .finally(() => setBusy(false));
  };

  const go = useRef<HTMLButtonElement>(null);
  const awaited = useRef<Shelved | null>(null);
  const drop = useCallback(() => {
    awaited.current = null;
    setBringing(false);
  }, []);
  useEffect(() => drop, [drop]);

  const look = (entry: Shelved) => {
    if (awaited.current) return;
    // Each press is an answer of its own, so one that was dropped is told from the next for the same plugin.
    const asked = { ...entry };
    awaited.current = asked;
    setBringing(true);
    setTrouble(undefined);
    const answered = (then: () => void) => {
      if (awaited.current !== asked) return;
      drop();
      then();
    };
    (entry.carried ? pluginLookOwn : directoryInstall)(entry.id)
      .then((looked) =>
        answered(() =>
          looked.kind === "card"
            ? onCard(looked)
            : setTrouble(refusedAs(looked.code, looked.about)),
        ),
      )
      .catch((problem) => answered(() => setTrouble(troubleOf(problem))));
  };

  const choose = (entry: Shelved | null) => {
    drop();
    setTrouble(undefined);
    setChosen(entry);
  };

  const said = refreshed ?? (shelf && STANDING[shelf.standing]);
  const found = shelf ? shelvedFor(shelf.entries, sought) : [];
  if (waits) return null;
  return (
    <Modal
      title={t("pluginsExplore")}
      wide="page"
      first={go}
      onClose={onClose}
      closable
      foot={
        chosen && (
          <ChosenFoot
            entry={chosen}
            go={go}
            bringing={bringing}
            onLook={() => look(chosen)}
            trouble={trouble}
          />
        )
      }
    >
      {chosen ? (
        <Chosen
          entry={chosen}
          onBack={() => choose(null)}
          onKeyword={(keyword) => {
            choose(null);
            setSought({ ...NOTHING_SOUGHT, asked: keyword });
          }}
        />
      ) : (
        <>
          <div className="flex items-center gap-2">
            <input
              {...searchField}
              ref={search}
              type="search"
              value={sought.asked}
              onChange={(event) => setSought({ ...sought, asked: event.target.value })}
              placeholder={t("explorerSearch")}
              aria-label={t("explorerSearch")}
              disabled={!shelf?.entries.length}
              className={`min-w-0 flex-1 rounded-[10px] border border-line bg-bg px-3 py-1.5 text-[13px] ${off}`}
            />
            {shelf?.standing === "ready" && shelf.entries.length > 0 && (
              <PluginSift
                sought={sought}
                onSought={setSought}
                filed={filedUnder(shelf.entries)}
                orders
              />
            )}
            <button
              ref={renew}
              type="button"
              onClick={refresh}
              disabled={busy}
              className={standing === "ready" ? mild : strong}
            >
              {t("explorerRefresh")}
            </button>
          </div>
          <p role="status" className="mt-4 text-[13px] text-faint empty:hidden">
            {said && t(said)}
          </p>
          {shelf?.paused?.length ? (
            <div role="alert" className="mt-4">
              <Note kind="warn" title={fill("explorerPaused", shelf.paused.join(" · "))}>
                {t("explorerPausedWhy")}
              </Note>
            </div>
          ) : null}
          {(sought.asked.trim() || sought.category) && found.length === 0 && (
            <p className="mt-4 text-[13px] text-faint">{t("explorerNone")}</p>
          )}
          <Entries entries={found} onChoose={choose} />
          {shelf && !peopled(shelf) && (
            <p className="mt-4 text-[12.5px] text-faint">
              {t(shelf.community ? "explorerFirst" : "explorerCommunityOff")}{" "}
              <AuthorsGuide
                said={t(shelf.community ? "explorerCreateFirst" : "pluginsCreate")}
                onTrouble={setTrouble}
              />
            </p>
          )}
        </>
      )}
      {!chosen && <Trouble said={trouble} className="mt-3" />}
    </Modal>
  );
}

function Trouble({ said, className }: { said?: string; className: string }) {
  if (!said) return null;
  return (
    <p role="alert" className={`${className} text-[12.5px] text-urgent [overflow-wrap:anywhere]`}>
      {said}
    </p>
  );
}

interface KeywordsProps {
  all: string[];
  onKeyword: (keyword: string) => void;
}

function Keywords({ all, onKeyword }: KeywordsProps) {
  if (all.length === 0) return null;
  return (
    <span className="mt-2.5 flex flex-wrap gap-1">
      {all.map((one) => (
        <button
          key={one}
          type="button"
          aria-label={fill("explorerFindKeyword", one)}
          onClick={() => onKeyword(one)}
          className="rounded-full bg-hover px-2 py-px text-[10.5px] text-soft hover:text-ink"
        >
          {one}
        </button>
      ))}
    </span>
  );
}

// Its author's own words, so they are only ever text.
function About({ id }: { id: string }) {
  const [said, setSaid] = useState<string | null>(null);
  useEffect(() => {
    let gone = false;
    directoryAbout(id)
      .then((about) => gone || setSaid(about))
      .catch(() => {});
    return () => {
      gone = true;
    };
  }, [id]);
  if (!said) return null;
  return (
    <p
      data-about=""
      className="mt-2 whitespace-pre-line text-[12.5px] leading-relaxed text-soft [overflow-wrap:anywhere]"
    >
      {said}
    </p>
  );
}

function Newest({ entry, newest }: { entry: Shelved; newest: NonNullable<Shelved["newest"]> }) {
  const withdrawn = newest.code === "withdrawn";
  const title = withdrawn ? "explorerNewerWithdrawn" : "explorerNewer";
  return (
    <div className="mt-3">
      <Note
        kind={withdrawn ? "warn" : "na"}
        title={entry.opens ? fill(title, newest.version) : t("explorerNoneRuns")}
      >
        {withdrawn ? t("explorerNewerBefore") : refusedAs(newest.code, newest.about)}
      </Note>
    </div>
  );
}

interface ChosenFootProps {
  entry: Shelved;
  go: React.RefObject<HTMLButtonElement | null>;
  bringing: boolean;
  onLook: () => void;
  trouble?: string;
}

function ChosenFoot({ entry, go, bringing, onLook, trouble }: ChosenFootProps) {
  const step = entry.permissions.length > 0 ? "pluginChoose" : "pluginContinue";
  return (
    <>
      <Trouble said={trouble} className="mb-2.5" />
      <div className="flex justify-end">
        <button
          ref={go}
          type="button"
          onClick={onLook}
          disabled={entry.installed !== null || entry.another !== null || !entry.opens}
          aria-busy={bringing}
          className={`${strong} ${bringing ? "motion-safe:animate-pulse" : ""}`}
        >
          {entry.installed === null
            ? t(bringing && !entry.carried ? "helpPicturesBringing" : step)
            : fill("explorerInstalledAt", entry.installed)}
        </button>
      </div>
    </>
  );
}

interface ChosenProps {
  entry: Shelved;
  onBack: () => void;
  onKeyword: (keyword: string) => void;
}

function Chosen({ entry, onBack, onKeyword }: ChosenProps) {
  const back = useRef<HTMLButtonElement>(null);
  useEffect(() => back.current?.focus(), []);
  return (
    <div>
      <button
        ref={back}
        type="button"
        onClick={onBack}
        className="rounded-md text-[12.5px] text-accent hover:underline"
      >
        ← {t("explorerBack")}
      </button>
      <div className="mt-3 flex items-baseline gap-2">
        <h3 className="text-[13px] font-semibold">{entry.name}</h3>
        <PluginMark official={entry.official} from="listed" />
      </div>
      <p className="text-[12.5px] text-faint">
        {[
          fill("pluginBy", entry.author),
          fill("pluginVersion", entry.version),
          ...(entry.on ? [dateSaid(entry.on, stamp(new Date()))] : []),
          entry.id,
        ].join(" · ")}
      </p>
      {entry.description && <p className="mt-2 text-[13px] leading-relaxed">{entry.description}</p>}
      <About id={entry.id} />
      <Keywords all={entry.keywords} onKeyword={onKeyword} />
      {entry.another !== null && (
        <div className="mt-4">
          <Note kind="warn" title={t("explorerAnother")}>
            {refusedAs("anotherHere", entry.another)}
          </Note>
        </div>
      )}
      {entry.installed === null && entry.newest && <Newest entry={entry} newest={entry.newest} />}
      {entry.permissions.length > 0 && (
        <>
          <h4 className="mt-4 text-[12.5px] font-semibold text-soft">{t("explorerAsks")}</h4>
          <ul>
            {entry.permissions.map((one) => (
              <li
                key={`${one.id} ${one.required}`}
                className="flex items-center gap-3 border-b border-hair py-1.5 text-[13px]"
              >
                <span className="min-w-0 flex-1">{canOf(one.id)}</span>
                <span className={`text-[11.5px] font-medium ${TONE[one.class]}`}>
                  {t(CLASS_WORD[one.class])}
                </span>
                {one.required && (
                  <span className="text-[11.5px] text-faint">{t("pluginRequired")}</span>
                )}
              </li>
            ))}
          </ul>
        </>
      )}
      {entry.installed === null && (
        <p className="mt-3 text-[11.5px] text-faint">{t("explorerAsksNote")}</p>
      )}
    </div>
  );
}

interface EntriesProps {
  entries: Shelved[];
  onChoose: (entry: Shelved) => void;
}

function Entries({ entries, onChoose }: EntriesProps) {
  if (entries.length === 0) return null;
  return (
    <ul className="mt-4 grid gap-2 sm:grid-cols-2">
      {entries.map((entry) => (
        <li key={entry.id}>
          <button
            type="button"
            data-entry={entry.id}
            onClick={() => onChoose(entry)}
            className="flex h-full w-full flex-col rounded-[10px] border border-hair px-3 py-2.5 text-left hover:bg-hover"
          >
            <span className="flex items-baseline gap-2">
              <span className="min-w-0 truncate text-[13px] font-semibold">{entry.name}</span>
              <PluginMark official={entry.official} from="listed" />
              {entry.installed !== null && (
                <span className="ml-auto shrink-0 text-[11.5px] text-faint">
                  {fill("explorerInstalledAt", entry.installed)}
                </span>
              )}
            </span>
            {entry.description && (
              <span className="mt-0.5 line-clamp-2 block text-[12.5px] text-soft">
                {entry.description}
              </span>
            )}
            <span className="mt-auto pt-1 text-[11.5px] text-faint">
              {fill("pluginBy", entry.author)}
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}
