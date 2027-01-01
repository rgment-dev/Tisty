import { Fragment, useState } from "react";
import type { MirrorFile, MirrorLands, MirrorPlace, MirrorShown } from "../api/pluginMirrors";
import { fill, perCount, t } from "../locales";
import type { MirrorsAsked } from "../plugins/asking/asking";
import { Answers, type Asking, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import { MIRROR_WAYS, mirrorLimits, namesEach, ownSaid, partSaid, titled } from "./mirrorWords";
import PathSaid from "./PathSaid";
import { placeEndingsSaid } from "./placeWords";
import ScriptsNamed from "./ScriptsNamed";
import { plainToSee } from "./unseen";

const DOES = {
  makes: "pluginMirrorMakes",
  changes: "pluginMirrorChanges",
  adopts: "pluginMirrorAdopts",
  brings: "pluginMirrorBrings",
  joins: "pluginMirrorJoins",
  removes: "pluginMirrorRemoves",
  waits: "pluginMirrorWaits",
} as const;

const TAKEN = { obeyed: "pluginMirrorObeyed", runnable: "pluginMirrorRuns" } as const;

function Which({ one }: { one: MirrorShown }) {
  if (one.lands)
    return (
      <>
        <p>{perCount("pluginMirrorComes", one.docs)}</p>
        <p className="mt-1 text-[11.5px] text-soft">{t("pluginMirrorComesWhy")}</p>
      </>
    );
  const { titles } = one.of;
  if (namesEach(one.of))
    return (
      <>
        {titles.length > 0 && (
          <p>
            {perCount("pluginMirrorThese", titles.length)} {titles.map(titled).join(", ")}
          </p>
        )}
        {one.of.own.length > 0 && <p>{ownSaid(one.of)}</p>}
      </>
    );
  return (
    <>
      <p>{perCount("pluginMirrorEvery", one.docs)}</p>
      <ul className="mt-1 list-disc pl-5 text-soft">
        {mirrorLimits(one.of).map((said) => (
          <li key={said}>{said}</li>
        ))}
      </ul>
      {one.new && <p className="mt-1">{t("pluginMirrorNew")}</p>}
    </>
  );
}

function Head({ said }: { said: string }) {
  return (
    <>
      <span className="mt-1 block text-[11.5px] text-hue-amber">{t("pluginMirrorHead")}</span>
      <span className="mt-1 block max-h-40 overflow-auto whitespace-pre-wrap [overflow-wrap:anywhere] rounded-md border border-hair px-2 py-1 font-mono text-[11.5px]">
        {said.split("\n").map(plainToSee).join("\n")}
      </span>
    </>
  );
}

function Place({ one, mirror }: { one: MirrorPlace; mirror: MirrorShown }) {
  const every = !namesEach(mirror.of);
  const endings = placeEndingsSaid(one.endings);
  return (
    <li className="py-1">
      <span className="font-semibold">{plainToSee(one.title)}</span>
      <span className="block text-[11.5px] text-soft">
        <PathSaid at={one.at} />
      </span>
      {endings && <span className="block text-[11.5px] text-soft">{endings}</span>}
      {one.fresh && (
        <span className="block text-[11.5px] text-hue-amber">
          {mirror.way === "in"
            ? t("pluginMirrorFreshIn")
            : perCount("pluginMirrorFresh", mirror.docs)}
        </span>
      )}
      {one.to.map(({ path, head, part, scripts }) => (
        <Fragment key={`${path} ${part?.kind} ${part?.at}`}>
          {mirror.lands && path && (
            <span className="block text-[11.5px] text-soft">
              {t("pluginMirrorInside")} <PathSaid at={path} />
            </span>
          )}
          {(every || part) && !mirror.lands && (
            <span className="block text-[11.5px] text-soft">
              {t("pluginMirrorPath")}{" "}
              <PathSaid at={path.split("{title}").join(`{${t("pluginMirrorTitle")}}`)} />
            </span>
          )}
          {part && <span className="block text-[11.5px] text-ink">{partSaid(part)}</span>}
          {scripts.length > 0 && (
            <span className="block text-[11.5px]">
              <ScriptsNamed scripts={scripts} />
            </span>
          )}
          {head && <Head said={head} />}
        </Fragment>
      ))}
    </li>
  );
}

function File({ one, comes }: { one: MirrorFile; comes: boolean }) {
  return (
    <li className="py-1.5">
      <PathSaid at={one.at} />
      <span className="block text-soft">
        {!(comes && one.title === null) && `${titled(one.title)} · `}
        {one.said ?? t(DOES[one.does])}
      </span>
      {one.part && <span className="block text-soft">{partSaid(one.part)}</span>}
      {one.taken && <span className="block text-hue-amber">{t(TAKEN[one.taken])}</span>}
    </li>
  );
}

// Chosen by the person each time it is new: what comes may be a lot, and it stays where it is put.
const ROOT = "~root";
const UNCHOSEN = "";

const chosenIn = ({ lands }: MirrorShown): string => {
  if (!lands?.chosen) return UNCHOSEN;
  return lands.chosen.folder ?? ROOT;
};

interface LandsProps {
  readonly lands: MirrorLands;
  readonly picked: string;
  readonly onPick: (folder: string) => void;
}

function Lands({ lands, picked, onPick }: LandsProps) {
  if (!lands.root && lands.folders.length === 0)
    return <p className="mt-3 text-hue-amber">{t("pluginMirrorLandsNone")}</p>;
  return (
    <label className="mt-3 flex items-center gap-2">
      {t("pluginMirrorLands")}
      <select
        value={picked}
        onChange={(event) => onPick(event.target.value)}
        className="min-w-0 flex-1 rounded-md border border-line bg-bg px-1.5 py-0.5 text-[12.5px]"
      >
        <option value={UNCHOSEN} disabled>
          {t("pluginScopePick")}
        </option>
        {lands.root && <option value={ROOT}>{t("unfiled")}</option>}
        {lands.folders.map((folder) => (
          <option key={folder.id} value={folder.id}>
            {plainToSee(folder.path)}
          </option>
        ))}
      </select>
    </label>
  );
}

interface MirrorProps {
  readonly one: MirrorShown;
  readonly picked: string;
  readonly onPick: (folder: string) => void;
}

function Mirror({ one, picked, onPick }: MirrorProps) {
  const { was, some, more } = one;
  const asks = one.asks.out || one.asks.back;
  return (
    <section className="mt-4 border-hair text-[12.5px] leading-relaxed text-ink [&+&]:border-t [&+&]:pt-4">
      <p>{t(MIRROR_WAYS[one.way])}</p>
      {one.shaped && <p className="mt-1">{t("pluginMirrorShaped")}</p>}
      <div className="mt-2">
        <Which one={one} />
      </div>
      {was && was.docs !== one.docs && (
        <p className="mt-1">{perCount("pluginMirrorWas", was.docs)}</p>
      )}
      <ul className="mt-2">
        {one.places.map((place) => (
          <Place key={place.at} one={place} mirror={one} />
        ))}
      </ul>
      {was && was.gone.length > 0 && (
        <div className="mt-1">
          {t("pluginMirrorGone")}
          <ul>
            {was.gone.map((place, n) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: they never move, and two may have no path.
              <li key={n}>
                {place ? (
                  <>
                    {plainToSee(place.title)}{" "}
                    <span className="text-[11.5px]">
                      <PathSaid at={place.at} />
                    </span>
                  </>
                ) : (
                  t("pluginMirrorGoneNow")
                )}
              </li>
            ))}
          </ul>
        </div>
      )}
      {one.lands && <Lands lands={one.lands} picked={picked} onPick={onPick} />}
      <h3 className="mt-3 text-[11.5px] text-soft">{perCount("pluginMirrorFiles", one.files)}</h3>
      {some.length > 0 && (
        <ul className="mt-1 max-h-56 overflow-auto rounded-[10px] border border-hair px-3 py-1 text-[11.5px]">
          {some.map((file) => (
            <File
              key={`${file.at} ${file.part?.kind} ${file.part?.at} ${file.title} ${file.does}`}
              one={file}
              comes={one.lands !== null || one.new}
            />
          ))}
          {more > 0 && <li className="py-1.5 text-soft">{perCount("pluginMirrorMore", more)}</li>}
        </ul>
      )}
      {asks && <p className="mt-2 text-[11.5px] text-soft">{t("pluginMirrorAsks")}</p>}
      {one.first && !asks && (
        <p className="mt-2 text-[11.5px] text-soft">{t("pluginMirrorFirst")}</p>
      )}
    </section>
  );
}

/** What a plugin wants kept in step from now on, with every file it would touch today: the person says yes to all of it or to none. */
export default function MirrorsAsking({ asked, question }: Asking<MirrorsAsked>) {
  const answer = useAnswer(question);
  const { mirrors } = asked.shown;
  const [picked, setPicked] = useState(() => mirrors.map(chosenIn));
  const brings = mirrors.some((one) => one.lands);
  const unpicked = mirrors.some((one, n) => one.lands && picked[n] === UNCHOSEN);
  const marked = brings ? picked.map((folder) => (folder === ROOT ? "" : folder)) : [];
  const again = mirrors.some((one) => one.was);
  const out = mirrors.some((one) => one.way !== "in");
  return (
    <Modal
      title={fill(again ? "pluginMirrorsAgain" : "pluginMirrorsTitle", asked.plugin)}
      wide
      uncalled
      onClose={answer.no}
      foot={
        <>
          <Trouble said={answer.trouble} foot />
          <Answers
            answer={answer}
            yes={t("pluginMirrorsYes")}
            no={t("cancel")}
            marked={marked}
            unread={unpicked}
            foot
          />
        </>
      }
    >
      {mirrors.map((one, n) => (
        <Mirror
          // biome-ignore lint/suspicious/noArrayIndexKey: they come in the order asked and never move.
          key={n}
          one={one}
          picked={picked[n] ?? UNCHOSEN}
          onPick={(folder) => setPicked((was) => was.map((it, at) => (at === n ? folder : it)))}
        />
      ))}
      <p className="mt-3 text-[11.5px] leading-relaxed text-faint">
        {out && `${t("pluginMirrorsYours")} `}
        {t("pluginMirrorsHere")}
      </p>
    </Modal>
  );
}
