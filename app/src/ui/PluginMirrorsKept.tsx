import { type ReactNode, useEffect, useRef, useState } from "react";
import { type WaitingShown, waitingShown } from "../api/clashes";
import { onTold } from "../api/events";
import type { Kept } from "../api/pluginKeeping";
import {
  type KeptMirror,
  type KeptPart,
  type MirrorKeeps,
  type MirrorPart,
  pluginMirrorsKept,
} from "../api/pluginMirrors";
import { fill, perCount, t } from "../locales";
import { isOn } from "../plugins/kept/keeping";
import type { PlaceState } from "../plugins/kept/types";
import { saidPlainly } from "../refusal";
import { Opened } from "./ClashNotice";
import { MIRROR_WAYS, mirrorLimits, namesEach, ownSaid, placeCalled, titled } from "./mirrorWords";
import PlaceSaid from "./PlaceSaid";
import PluginMirrorAsks from "./PluginMirrorAsks";
import PluginMirrorPlace from "./PluginMirrorPlace";
import { useMirrorRemoving } from "./PluginMirrorRemoving";
import PluginMirrorsStuck from "./PluginMirrorsStuck";
import { placeEndingsSaid } from "./placeWords";
import { Group, mild } from "./Rows";
import { plainToSee } from "./unseen";

const TITLES_SHOWN = 5;

function Which({ what: { of, comes, docs, new: takesNew } }: { what: MirrorKeeps }) {
  const { titles } = of;
  if (comes)
    return docs === null ? null : (
      <span className="block text-soft">{perCount("pluginMirrorComes", docs)}</span>
    );
  if (!namesEach(of)) {
    const limits = mirrorLimits(of);
    return (
      <span className="block text-soft">
        {docs === null ? t("pluginMirrorsEvery") : perCount("pluginMirrorEvery", docs)}
        {limits.length > 0 && ` ${limits.join(" · ")}`}
        {takesNew && <span className="block">{t("pluginMirrorNew")}</span>}
      </span>
    );
  }
  const more = titles.length - TITLES_SHOWN;
  return (
    <span className="block text-soft">
      {titles.length > 0 && `${perCount("pluginMirrorThese", titles.length)} `}
      {titles.slice(0, TITLES_SHOWN).map(titled).join(", ")}
      {more > 0 && ` ${perCount("pluginMirrorsMoreDocs", more)}`}
      {of.own.length > 0 && <span className="block">{ownSaid(of)}</span>}
    </span>
  );
}

const placeName = (what: MirrorKeeps, place: string): string => {
  const one = what.places.find((one) => one.place === place);
  if (one?.chosen) return plainToSee(one.chosen.title);
  const said = t(one?.notHere ? "pluginMirrorsNotHere" : "pluginMirrorsUnchosen");
  return [placeCalled(place), said].filter(Boolean).join(" · ");
};

const partName = (what: MirrorKeeps, { doc, place }: KeptPart): string =>
  [doc && titled(doc.title), place && placeName(what, place)].filter(Boolean).join(" · ");

const pausedSaid = (by: KeptPart["by"]) => {
  if (by.length > 1) return "pluginMirrorsPartBoth";
  return by[0] === "person" ? "pluginMirrorsPartMine" : "pluginMirrorsPartIts";
};

/** The way to what waits for the person, one window after another. Those not seen yet go first the next time. */
function Decide({
  reviews,
  label,
  className,
  stands,
  children,
}: Readonly<{
  reviews: readonly string[];
  label: string;
  className: string;
  /** It says how the mirror stands. */
  stands: boolean;
  children: ReactNode;
}>) {
  const [open, setOpen] = useState<{ shown: WaitingShown; rest: readonly string[] } | null>(null);
  const [trouble, setTrouble] = useState<string>();
  const seen = useRef(new Set<string>());
  const asked = useRef(0);
  const asking = useRef(false);
  const next = async (all: readonly string[], tells: boolean) => {
    asked.current += 1;
    const mine = asked.current;
    // The one answered goes at once: closed while the next is read, it would come back with it.
    setOpen(null);
    let problem: unknown;
    let said = false;
    for (const [nth, review] of all.entries()) {
      try {
        const shown = await waitingShown(review);
        if (mine !== asked.current) return;
        seen.current.add(review);
        if (shown === false) break;
        if (shown === true) {
          said = true;
          continue;
        }
        setOpen({ shown, rest: all.slice(nth + 1) });
        return;
      } catch (failed) {
        // One yes may have been for several of them.
        problem = failed;
      }
    }
    if (tells && problem && !said && mine === asked.current) setTrouble(saidPlainly(problem));
  };
  const begin = () => {
    if (asking.current) return;
    asking.current = true;
    setTrouble(undefined);
    const fresh = reviews.filter((one) => !seen.current.has(one));
    void next([...fresh, ...reviews.filter((one) => seen.current.has(one))], true).finally(() => {
      asking.current = false;
    });
  };
  return (
    <>
      {reviews.length > 0 ? (
        <button
          type="button"
          aria-label={label}
          onClick={begin}
          className={`${className} underline`}
          data-stands={stands || undefined}
        >
          {children}
        </button>
      ) : (
        <span className={className} data-stands={stands || undefined}>
          {children}
        </span>
      )}
      {trouble && (
        <span role="alert" className="block text-urgent">
          {trouble}
        </span>
      )}
      {open && (
        <Opened
          key={open.shown.review}
          shown={open.shown}
          onDone={() => void next(open.rest, false)}
          onClose={() => setOpen(null)}
        />
      )}
    </>
  );
}

function Stands({ one, names }: Readonly<{ one: KeptMirror; names: string }>) {
  const { said, waits, like, files, reviews, decides } = one;
  const some = like < files ? `${fill("pluginMirrorsSome", String(like), String(files))} ` : "";
  const stands = `${some}${said}`;
  const colour = waits ? "text-hue-amber" : "text-ink";
  // What stands worse is told, and what waits is still within reach.
  const apart = reviews.length > 0 && !decides;
  const words = apart ? perCount("pluginMirrorsDecide", reviews.length) : stands;
  return (
    <>
      {apart && (
        <span className={`block ${colour}`} data-stands>
          {stands}
        </span>
      )}
      <Decide
        reviews={reviews}
        label={`${words} ${names}`}
        className={`block text-left ${apart ? "text-hue-amber" : colour}`}
        stands={!apart}
      >
        {words}
      </Decide>
    </>
  );
}

interface Acts {
  readonly working: boolean;
  readonly onPause: (what: MirrorPart, paused: boolean) => void;
  /** The person said where one goes on this computer, or that it does not. */
  readonly onPlaced: () => void;
}

interface Row extends Acts {
  readonly id: string;
  readonly from: Kept["row"];
  readonly on: boolean;
  readonly one: KeptMirror;
  readonly onRemove: (mirror: string) => void;
}

/** One in a Linux that is off is where it was: it only has to be turned on. */
const strayed = (state: PlaceState): boolean => state !== "ready" && state !== "stopped";

/** Only an open plugin takes the yes, and only it knows which files come in until they were let in once. */
const insteadOf = (on: boolean, what: MirrorKeeps, name: string, known: boolean): string | null => {
  if (!on) return fill("pluginMirrorsChooseOn", name);
  if (known) return null;
  return what.comes || what.new ? fill("pluginMirrorsChooseIts", name) : null;
};

function Mirror({ id, from, on, one, working, onPause, onPlaced, onRemove }: Row) {
  const { mirror, what, letGo, covered, covers, parts, leeway } = one;
  const paused = one.paused.length > 0;
  if (!what)
    return (
      <li className="border-b border-hair py-2 text-[11.5px] text-hue-amber">
        {t("pluginMirrorsNewerOne")}
      </li>
    );
  const names = what.places.map(({ place }) => placeName(what, place)).join(", ");
  const goes = t(paused ? "pluginMirrorsGoOn" : "pluginMirrorsPause");
  const cameCovered = perCount("pluginMirrorsCovered", covered);
  return (
    <li data-mirror={mirror} tabIndex={-1} className="border-b border-hair py-2 text-[11.5px]">
      <div className="flex items-start gap-3">
        <span className="min-w-0 flex-1">
          {what.places.map(({ place, chosen, notHere }) => (
            <span key={place} className="block text-ink">
              {chosen && !strayed(chosen.state) ? (
                <PlaceSaid title={chosen.title} at={chosen.at} />
              ) : (
                <PluginMirrorPlace
                  id={id}
                  from={from}
                  mirror={mirror}
                  place={place}
                  notHere={notHere}
                  was={chosen}
                  instead={insteadOf(on, what, from.name, chosen?.brings === true)}
                  working={working}
                  onAnswered={onPlaced}
                />
              )}
              {chosen && chosen.endings.length > 0 && (
                <span className="block text-soft">{placeEndingsSaid(chosen.endings)}</span>
              )}
            </span>
          ))}
          <span className="block text-soft">{t(MIRROR_WAYS[what.way])}</span>
          <Which what={what} />
          <Stands one={one} names={names} />
          {letGo > 0 && (
            <span className="block text-soft">{perCount("pluginMirrorsLetGo", letGo)}</span>
          )}
          {covered > 0 && (
            <Decide
              reviews={covers}
              label={`${cameCovered} ${names}`}
              className="block text-left text-soft"
              stands={false}
            >
              {cameCovered}
            </Decide>
          )}
        </span>
        <span className="flex flex-wrap justify-end gap-2">
          <button
            type="button"
            aria-label={`${goes}: ${names}`}
            onClick={() => onPause({ mirror }, !paused)}
            disabled={working}
            className={mild}
          >
            {goes}
          </button>
          <button
            type="button"
            aria-label={`${t("pluginMirrorsRemove")}: ${names}`}
            onClick={() => onRemove(mirror)}
            disabled={working}
            className={mild}
          >
            {t("pluginMirrorsRemove")}
          </button>
        </span>
      </div>
      {leeway && (
        <PluginMirrorAsks
          id={id}
          plugin={from.name}
          mirror={mirror}
          names={names}
          leeway={leeway}
        />
      )}
      {parts.length > 0 && (
        <ul className="mt-1 space-y-1">
          {parts.map((part) => {
            const name = partName(what, part);
            const { doc, place, by } = part;
            return (
              <li key={`${doc?.doc} ${place}`} className="flex items-center gap-3">
                <span className="min-w-0 flex-1 text-soft [overflow-wrap:anywhere]">
                  {fill(pausedSaid(by), name)}
                </span>
                {!paused && (
                  <button
                    type="button"
                    aria-label={`${t("pluginMirrorsGoOn")}: ${name}`}
                    onClick={() => onPause({ mirror, doc: doc?.doc ?? null, place }, false)}
                    disabled={working}
                    className={mild}
                  >
                    {t("pluginMirrorsGoOn")}
                  </button>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </li>
  );
}

interface Props extends Acts {
  readonly id: string;
  readonly kept: Kept;
  /** The one a notice was about, to bring into sight once. */
  readonly at?: { readonly mirror: string } | null;
  readonly onRemoved: () => void;
}

/** The mirrors of one plugin as they were last read, and whether the last look failed. */
interface Told {
  readonly of: string;
  readonly all: readonly KeptMirror[];
  readonly trouble: boolean;
}

const none = (of: string): Told => ({ of, all: [], trouble: false });

/** The folders one plugin keeps in step with Tisty, how each stands on this computer, and the person's word over it. */
export default function PluginMirrorsKept({
  id,
  kept,
  at = null,
  working,
  onPause,
  onPlaced,
  onRemoved,
}: Props) {
  const removing = useMirrorRemoving(id, kept, onRemoved);
  const [{ of, all, trouble }, setTold] = useState<Told>(() => none(id));
  useEffect(() => {
    let here = true;
    let asked = 0;
    const look = () => {
      asked += 1;
      const mine = asked;
      const last = () => here && mine === asked;
      pluginMirrorsKept(id)
        .then((said) => last() && setTold({ ...none(id), all: said ?? [] }))
        // The rows stay, as the person may be deciding in the window of one.
        .catch(
          () =>
            last() && setTold((was) => ({ ...(was.of === id ? was : none(id)), trouble: true })),
        );
    };
    look();
    const heard = onTold("pluginMirrors", look);
    return () => {
      here = false;
      void heard.then((off) => off()).catch(() => undefined);
    };
  }, [id, kept]);

  const list = useRef<HTMLUListElement>(null);
  const brought = useRef<typeof at>(null);
  useEffect(() => {
    if (!at || brought.current === at || of !== id) return;
    const rows = [...(list.current?.querySelectorAll<HTMLElement>("[data-mirror]") ?? [])];
    const row = rows.find((one) => one.dataset.mirror === at.mirror);
    if (!row) return;
    brought.current = at;
    row.scrollIntoView({ block: "center" });
    row.focus({ preventScroll: true });
  }, [at, all, of, id]);

  if (all.length === 0 && !trouble && !removing.dialog) return <PluginMirrorsStuck of={id} />;
  return (
    <>
      <Group as="h4" label={t("pluginMirrorsKept")} />
      <PluginMirrorsStuck of={id} />
      {trouble && (
        <p role="alert" className="mt-3 text-[11.5px] text-urgent">
          {t("pluginMirrorsKeptTrouble")}
        </p>
      )}
      {all.length > 0 && (
        <ul ref={list} data-mirrors-kept>
          {all.map((one) => (
            <Mirror
              key={`${of} ${one.mirror}`}
              id={id}
              from={kept.row}
              on={isOn(kept.row, kept.paused)}
              one={one}
              working={working || removing.looking}
              onPause={onPause}
              onPlaced={onPlaced}
              onRemove={removing.ask}
            />
          ))}
        </ul>
      )}
      {removing.trouble && (
        <p role="alert" className="mt-3 text-[11.5px] text-urgent">
          {removing.trouble}
        </p>
      )}
      {removing.dialog}
    </>
  );
}
