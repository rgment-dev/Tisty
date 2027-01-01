import type { ReactNode } from "react";
import type { MirrorUndoneFile } from "../api/pluginMirrors";
import { fill, perCount, t } from "../locales";
import type { MirrorUndoneAsked } from "../plugins/asking/asking";
import { Answers, type Asking, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { plainToSee } from "./unseen";

const TAKEN = { obeyed: "pluginMirrorObeyed", runnable: "pluginMirrorRuns" } as const;

const titled = (title: string | null) => (title ? plainToSee(title) : t("untitledDoc"));

const only = (titles: readonly string[]) =>
  titles.length === 1
    ? fill("pluginUndoOne", titles[0] ?? "")
    : `${perCount("pluginUndoSeveral", titles.length)} ${titles.join(", ")}`;

const ends = (one: MirrorUndoneFile) =>
  one.stays ??
  (one.part === null ? t("pluginMirrorRemoves") : fill("pluginUndoPiece", plainToSee(one.part)));

function File({ one }: { one: MirrorUndoneFile }) {
  return (
    <li className="py-1.5">
      <PathSaid at={one.at} />
      <span className="block text-soft">
        {titled(one.title)} · {ends(one)}
      </span>
      {one.taken && <span className="block text-hue-amber">{t(TAKEN[one.taken])}</span>}
    </li>
  );
}

interface Props extends Asking<MirrorUndoneAsked> {
  /** Said instead of what the plugin wants, when it is the person who began it. */
  readonly title?: string;
  /** What is shown is about to be another. */
  readonly waits?: boolean;
  readonly children?: ReactNode;
}

/** What is to be kept in step no more. Every file that would go is named, and every one that stays says why. */
export default function MirrorUndoneAsking({ asked, question, title, waits, children }: Props) {
  const answer = useAnswer(question, asked.shown);
  const { whole, removes, halts, of, docs, places, goes, pieces, stays, some, more } = asked.shown;
  const leaves = !whole && !removes;
  return (
    <Modal
      title={
        title ?? fill(whole || leaves ? "pluginUndoTitle" : "pluginUndoFilesTitle", asked.plugin)
      }
      wide
      uncalled
      onClose={answer.no}
      foot={
        <>
          <Trouble said={answer.trouble} foot />
          <Answers
            answer={answer}
            yes={halts ? undefined : t(removes ? "pluginUndoFilesYes" : "pluginUndoYes")}
            no={t(halts ? "close" : "cancel")}
            unread={waits}
            foot
          />
        </>
      }
    >
      <div className="text-[12.5px] leading-relaxed text-ink">
        {(whole || leaves) && <p>{t("pluginUndoStops")}</p>}
        {!removes && <p className="mt-1">{t("pluginUndoStays")}</p>}
        {of.length > 0 && <p>{only(of.map((one) => titled(one.title)))}</p>}
        {places.length > 0 && (
          <div className="mt-3">
            {whole ? perCount("pluginUndoDocs", docs) : t("pluginUndoFrom")}
            <ul className="mt-1">
              {places.map((place) => (
                <li key={place.at} className="py-1">
                  <span className="font-semibold">{plainToSee(place.title)}</span>
                  <span className="block text-[11.5px] text-soft">
                    <PathSaid at={place.at} />
                  </span>
                </li>
              ))}
            </ul>
          </div>
        )}
        {removes && (
          <div className="mt-3">
            {goes > 0 && <p>{perCount("pluginUndoTakes", goes)}</p>}
            {pieces > 0 && <p>{perCount("pluginUndoPieces", pieces)}</p>}
            {goes + pieces === 0 && <p>{t(halts ? "pluginUndoHalts" : "pluginUndoNone")}</p>}
            {stays > 0 && <p>{perCount("pluginUndoLeaves", stays)}</p>}
          </div>
        )}
        {some.length > 0 && (
          <ul className="mt-1 max-h-56 overflow-auto rounded-[10px] border border-hair px-3 py-1 text-[11.5px]">
            {some.map((file) => (
              <File key={`${file.at} ${file.part} ${file.title}`} one={file} />
            ))}
            {more > 0 && <li className="py-1.5 text-soft">{perCount("pluginMirrorMore", more)}</li>}
          </ul>
        )}
        {removes && !whole && !halts && (
          <p className="mt-3 text-[11.5px] text-faint">{t("pluginUndoPaused")}</p>
        )}
        {leaves && (
          <p className="mt-3 text-[11.5px] text-faint">
            {fill("pluginUndoLetBack", t("pluginMirrorsGoOn"))}
          </p>
        )}
        {children}
      </div>
    </Modal>
  );
}
