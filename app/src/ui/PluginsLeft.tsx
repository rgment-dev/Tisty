import { useEffect, useState } from "react";
import { copied } from "../api/app";
import { type LeftText, pluginsLeft, pluginsLeftLetGo } from "../api/pluginKeeping";
import { PLUGIN_API_NEXT } from "../featureFlags";
import { stamped } from "../format";
import { fill, perCount, t } from "../locales";
import { troubleOf } from "../plugins/kept/keeping";
import { sure } from "../sure";
import { Band, mild } from "./Rows";

const placeOf = ({ to, title }: LeftText) => {
  if (to === "new") return t("pluginLeftNew");
  return title === null ? t("pluginLeftNoDoc") : title.trim() || t("untitledDoc");
};

interface Props {
  /** What the page read last: a plugin that goes may leave words here. */
  readonly from: unknown;
}

/** What the person wrote in plugins that are gone and was never saved. It goes when they say so, or with its document. */
export default function PluginsLeft({ from }: Props) {
  const [all, setAll] = useState<readonly LeftText[]>([]);
  const [open, setOpen] = useState<string | null>(null);
  const [taken, setTaken] = useState<string | null>(null);
  const [working, setWorking] = useState(false);
  const [note, setNote] = useState<{ text: string; bad: boolean } | null>(null);
  const [turn, setTurn] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: both only say that it may have changed
  useEffect(() => {
    if (!PLUGIN_API_NEXT) return;
    let here = true;
    pluginsLeft()
      .then((now) => here && setAll(now ?? []))
      .catch(() => undefined);
    return () => {
      here = false;
    };
  }, [from, turn]);

  if (all.length === 0 && !note) return null;
  const letGo = async (one: LeftText | null) => {
    const said = one
      ? fill("pluginLeftSure", one.plugin)
      : perCount("pluginLeftSureAll", all.length);
    if (!(await sure(said, { yes: t("pluginLeftDelete"), no: t("cancel") }))) return;
    setWorking(true);
    try {
      await pluginsLeftLetGo((one ? [one] : all).map((text) => text.id));
      setNote({ text: t(one ? "pluginLeftGone" : "pluginLeftGoneAll"), bad: false });
    } catch (problem) {
      setNote({ text: troubleOf(problem), bad: true });
    } finally {
      setWorking(false);
      setTurn((now) => now + 1);
    }
  };
  const copy = (one: LeftText) =>
    void copied(one.text)
      .then(() => setTaken(one.id))
      .catch((problem) => setNote({ text: troubleOf(problem), bad: true }));

  return (
    <section aria-label={t("pluginLeft")} data-left="" className="mt-10">
      <Band label={t("pluginLeft")} />
      {all.length > 0 && (
        <>
          <p className="-mt-1 mb-3 ml-1 text-[12.5px] leading-snug text-faint">
            {t("pluginLeftWhy")}
          </p>
          <ul className="border-t border-hair">
            {all.map((one) => (
              <li key={one.id} className="border-b border-hair py-2.5">
                <div className="flex items-center gap-3">
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[12.5px]">{placeOf(one)}</span>
                    <span className="block truncate text-[11.5px] text-faint">
                      {[one.plugin, stamped(one.at)].join(" · ")}
                    </span>
                  </span>
                  <button
                    type="button"
                    aria-expanded={open === one.id}
                    aria-label={`${t(open === one.id ? "pluginLeftHide" : "pluginLeftSee")}: ${placeOf(one)}`}
                    onClick={() => setOpen(open === one.id ? null : one.id)}
                    className={`shrink-0 ${mild}`}
                  >
                    {t(open === one.id ? "pluginLeftHide" : "pluginLeftSee")}
                  </button>
                  <button
                    type="button"
                    aria-label={`${t("pluginLeftDelete")}: ${placeOf(one)}`}
                    onClick={() => void letGo(one)}
                    disabled={working}
                    className={`shrink-0 ${mild}`}
                  >
                    {t("pluginLeftDelete")}
                  </button>
                </div>
                {open === one.id && (
                  <div className="mt-2.5 rounded-[10px] border border-hair p-3">
                    <p className="scroller max-h-60 overflow-y-auto text-[12.5px] leading-relaxed whitespace-pre-wrap [overflow-wrap:anywhere]">
                      {one.text}
                    </p>
                    <div className="mt-2.5 flex justify-end">
                      <button type="button" onClick={() => copy(one)} className={mild}>
                        {t(taken === one.id ? "asideCopied" : "copyIt")}
                      </button>
                    </div>
                  </div>
                )}
              </li>
            ))}
          </ul>
          {all.length > 1 && (
            <button
              type="button"
              onClick={() => void letGo(null)}
              disabled={working}
              className={`mt-3 ${mild}`}
            >
              {t("pluginLeftDeleteAll")}
            </button>
          )}
        </>
      )}
      {note && (
        <p
          role={note.bad ? "alert" : "status"}
          className={`mt-2 ml-1 text-[12.5px] ${note.bad ? "text-urgent" : "text-faint"}`}
        >
          {note.text}
        </p>
      )}
    </section>
  );
}
