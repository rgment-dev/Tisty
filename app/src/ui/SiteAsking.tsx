import { type FormEvent, useId, useState } from "react";
import type { SiteLooked } from "../api/pluginGivenSites";
import { fill, t } from "../locales";
import type { SiteAsked } from "../plugins/asking/asking";
import { troubleOf } from "../plugins/kept/keeping";
import { type Asking, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { mild, strong } from "./Rows";
import { useSettled } from "./settled";
import { plainToSee } from "./unseen";

/** The mark of a certificate as other programs show it, in pairs. */
export const markSaid = (mark: string): string => (mark.match(/../g) ?? []).join(":").toUpperCase();

function Found({ found, asks }: { found: SiteLooked; asks: boolean }) {
  return (
    <div data-site-found>
      <p className="text-[13px] text-ink">
        <PathSaid at={found.site} />
      </p>
      <p className="mt-1.5 text-[12.5px] leading-relaxed text-ink">
        {t(found.local ? "pluginSiteAtHome" : "pluginSiteOutside")}
      </p>
      {found.leads.length > 0 && (
        <p className="mt-1.5 text-[12.5px] leading-relaxed text-soft">
          {t("pluginSiteLeads")} <PathSaid at={found.leads.join(", ")} />
        </p>
      )}
      <p className="mt-1.5 text-[12.5px] leading-relaxed text-soft">
        {t(asks ? "pluginSitePowersAsked" : "pluginSitePowers")}
      </p>
      {found.uncovered && (
        <p className="mt-1.5 text-[12.5px] leading-relaxed text-ink">{t("pluginSiteUncovered")}</p>
      )}
      {found.silent && (
        <p className="mt-1.5 text-[12.5px] leading-relaxed text-soft">{t("pluginSiteSilent")}</p>
      )}
      {found.certificate && (
        <div className="mt-3 rounded-[10px] border border-hair px-3 py-2">
          <p className="text-[12.5px] leading-relaxed text-ink">{t("pluginSiteCertificate")}</p>
          <p className="mt-1 text-[11.5px] text-ink">
            <PathSaid at={markSaid(found.certificate)} />
          </p>
        </div>
      )}
    </div>
  );
}

/** Where the person writes or takes the address a plugin may connect to, and sees where it leads before they say yes. */
export default function SiteAsking({ asked, question }: Asking<SiteAsked>) {
  const { ready, busy, trouble, no, yes } = useAnswer(question);
  const [said, setSaid] = useState(asked.address);
  const [found, setFound] = useState<SiteLooked>();
  const [looking, setLooking] = useState(false);
  const [unfit, setUnfit] = useState<string>();
  // What was found is another question: a press meant for the one before never answers it.
  const seen = useSettled(found?.ticket ?? null);
  const field = useId();

  const look = async (e: FormEvent) => {
    e.preventDefault();
    if (!ready || looking || !said.trim()) return;
    setLooking(true);
    setUnfit(undefined);
    try {
      setFound(await asked.look(said));
    } catch (problem) {
      setUnfit(troubleOf(problem));
    } finally {
      setLooking(false);
    }
  };
  const back = () => {
    setFound(undefined);
    setUnfit(undefined);
  };

  return (
    <Modal title={fill("pluginSiteTitle", asked.plugin)} wide uncalled onClose={no}>
      <p className="mb-3 text-[12.5px] leading-relaxed text-soft [overflow-wrap:anywhere]">
        {fill("pluginSiteWhy", plainToSee(asked.why))}
      </p>
      {found ? (
        <>
          <Found found={found} asks={asked.asks} />
          <p className="mt-3 text-[11.5px] leading-relaxed text-faint">{t("pluginSiteHere")}</p>
          <Trouble said={trouble} />
          <div className="mt-5 flex justify-end gap-2">
            <button type="button" className={`${mild} mr-auto`} disabled={busy} onClick={back}>
              {t("pluginSiteChange")}
            </button>
            <button type="button" className={mild} disabled={busy} onClick={no}>
              {t("pluginTargetsNo")}
            </button>
            <button
              type="button"
              className={strong}
              disabled={!ready || !seen}
              onClick={() => yes([found.ticket])}
            >
              {t("pluginSiteYes")}
            </button>
          </div>
        </>
      ) : (
        <form onSubmit={(e) => void look(e)}>
          <label htmlFor={field} className="text-[12.5px] text-ink">
            {t("pluginSiteAddress")}
          </label>
          <textarea
            id={field}
            value={said}
            rows={Math.min(5, 1 + Math.floor(said.length / 60))}
            disabled={looking}
            autoComplete="off"
            autoCorrect="off"
            autoCapitalize="off"
            spellCheck={false}
            placeholder={t("pluginSiteExample")}
            onChange={(e) => setSaid(e.target.value.replace(/[\r\n]+/g, ""))}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.nativeEvent.isComposing) void look(e);
            }}
            className="mt-1 block w-full resize-none rounded-md border border-line bg-bg px-2 py-1 font-mono text-[12.5px] text-ink [overflow-wrap:anywhere] disabled:opacity-50"
          />
          {asked.asks && (
            <p className="mt-1.5 text-[12.5px] leading-relaxed text-soft">
              {t("pluginSiteLookSeen")}
            </p>
          )}
          <Trouble said={unfit} />
          <div className="mt-5 flex justify-end gap-2">
            <button type="button" className={mild} onClick={no}>
              {t("pluginTargetsNo")}
            </button>
            <button type="submit" className={strong} disabled={!ready || looking || !said.trim()}>
              {t(looking ? "pluginSiteLooking" : "pluginSiteLook")}
            </button>
          </div>
        </form>
      )}
    </Modal>
  );
}
