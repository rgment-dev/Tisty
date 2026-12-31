import { useEffect, useState } from "react";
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
import { MIRROR_WAYS, mirrorLimits, namesEach, ownSaid, titled } from "./mirrorWords";
import PlaceSaid from "./PlaceSaid";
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
  const title = what.places.find((one) => one.place === place)?.chosen?.title;
  return title ? plainToSee(title) : t("pluginMirrorsUnchosen");
};

const partName = (what: MirrorKeeps, { doc, place }: KeptPart): string =>
  [doc && titled(doc.title), place && placeName(what, place)].filter(Boolean).join(" · ");

const pausedSaid = (by: KeptPart["by"]) => {
  if (by.length > 1) return "pluginMirrorsPartBoth";
  return by[0] === "person" ? "pluginMirrorsPartMine" : "pluginMirrorsPartIts";
};

interface Acts {
  readonly working: boolean;
  readonly onPause: (what: MirrorPart, paused: boolean) => void;
}

function Mirror({ one, working, onPause }: Acts & { readonly one: KeptMirror }) {
  const { mirror, what, said, waits, like, files, letGo, parts } = one;
  const paused = one.paused.length > 0;
  if (!what)
    return (
      <li className="border-b border-hair py-2 text-[11.5px] text-hue-amber">
        {t("pluginMirrorsNewerOne")}
      </li>
    );
  const names = what.places.map(({ place }) => placeName(what, place)).join(", ");
  const goes = t(paused ? "pluginMirrorsGoOn" : "pluginMirrorsPause");
  return (
    <li className="border-b border-hair py-2 text-[11.5px]">
      <div className="flex items-start gap-3">
        <span className="min-w-0 flex-1">
          {what.places.map(({ place, chosen }) => (
            <span key={place} className="block text-ink">
              {chosen ? (
                <PlaceSaid title={chosen.title} at={chosen.at} />
              ) : (
                t("pluginMirrorsUnchosen")
              )}
              {chosen && chosen.endings.length > 0 && (
                <span className="block text-soft">{placeEndingsSaid(chosen.endings)}</span>
              )}
            </span>
          ))}
          <span className="block text-soft">{t(MIRROR_WAYS[what.way])}</span>
          <Which what={what} />
          <span className={`block ${waits ? "text-hue-amber" : "text-ink"}`} data-stands>
            {like < files && `${fill("pluginMirrorsSome", String(like), String(files))} `}
            {said}
          </span>
          {letGo > 0 && (
            <span className="block text-soft">{perCount("pluginMirrorsLetGo", letGo)}</span>
          )}
        </span>
        <button
          type="button"
          aria-label={`${goes}: ${names}`}
          onClick={() => onPause({ mirror }, !paused)}
          disabled={working}
          className={mild}
        >
          {goes}
        </button>
      </div>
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
}

/** The folders one plugin keeps in step with Tisty, how each stands on this computer, and the person's word over it. */
export default function PluginMirrorsKept({ id, kept, working, onPause }: Props) {
  const [all, setAll] = useState<readonly KeptMirror[] | null>([]);
  useEffect(() => {
    let here = true;
    let asked = 0;
    const look = () => {
      asked += 1;
      const mine = asked;
      const last = () => here && mine === asked;
      pluginMirrorsKept(id)
        .then((said) => last() && setAll(said ?? []))
        .catch(() => last() && setAll(null));
    };
    look();
    const heard = onTold("pluginMirrors", look);
    return () => {
      here = false;
      void heard.then((off) => off()).catch(() => undefined);
    };
  }, [id, kept]);

  if (all?.length === 0) return null;
  return (
    <>
      <Group as="h4" label={t("pluginMirrorsKept")} />
      <PluginMirrorsStuck of={id} />
      {all === null ? (
        <p role="alert" className="mt-3 text-[11.5px] text-urgent">
          {t("pluginMirrorsKeptTrouble")}
        </p>
      ) : (
        <ul data-mirrors-kept>
          {all.map((one) => (
            <Mirror key={one.mirror} one={one} working={working} onPause={onPause} />
          ))}
        </ul>
      )}
    </>
  );
}
