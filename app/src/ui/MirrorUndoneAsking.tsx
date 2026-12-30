import type { MirrorUndoneFile } from "../api/pluginMirrors";
import { fill, perCount, t } from "../locales";
import type { MirrorUndoneAsked } from "../plugins/asking";
import { Answers, type Asking, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { plainToSee } from "./unseen";

const TAKEN = { obeyed: "pluginMirrorObeyed", runnable: "pluginMirrorRuns" } as const;

const titled = (title: string | null) => (title ? plainToSee(title) : t("untitledDoc"));

function File({ one }: { one: MirrorUndoneFile }) {
  return (
    <li className="py-1.5">
      <PathSaid at={one.at} />
      <span className="block text-soft">
        {titled(one.title)} · {one.stays ?? t("pluginMirrorRemoves")}
      </span>
      {one.taken && <span className="block text-hue-amber">{t(TAKEN[one.taken])}</span>}
    </li>
  );
}

/** What a plugin wants kept in step no more. Every file that would go is named, and every one that stays says why. */
export default function MirrorUndoneAsking({ asked, question }: Asking<MirrorUndoneAsked>) {
  const answer = useAnswer(question);
  const { whole, removes, of, docs, places, goes, some, more } = asked.shown;
  return (
    <Modal
      title={fill(whole ? "pluginUndoTitle" : "pluginUndoFilesTitle", asked.plugin)}
      wide
      uncalled
      onClose={answer.no}
      foot={
        <>
          <Trouble said={answer.trouble} foot />
          <Answers
            answer={answer}
            yes={t(removes ? "pluginUndoFilesYes" : "pluginUndoYes")}
            no={t("cancel")}
            foot
          />
        </>
      }
    >
      <div className="text-[12.5px] leading-relaxed text-ink">
        {whole && <p>{t("pluginUndoStops")}</p>}
        {!removes && <p className="mt-1">{t("pluginUndoStays")}</p>}
        {of && <p>{fill("pluginUndoOne", titled(of.title))}</p>}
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
          <p className="mt-3">
            {goes > 0 ? perCount("pluginUndoTakes", goes) : t("pluginUndoNone")}
          </p>
        )}
        {some.length > 0 && (
          <ul className="mt-1 max-h-56 overflow-auto rounded-[10px] border border-hair px-3 py-1 text-[11.5px]">
            {some.map((file) => (
              <File key={`${file.at} ${file.title}`} one={file} />
            ))}
            {more > 0 && <li className="py-1.5 text-soft">{perCount("pluginMirrorMore", more)}</li>}
          </ul>
        )}
        {removes && !whole && (
          <p className="mt-3 text-[11.5px] text-faint">{t("pluginUndoPaused")}</p>
        )}
      </div>
    </Modal>
  );
}
