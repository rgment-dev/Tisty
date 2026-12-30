import { type ReactNode, useState } from "react";
import type { AccountSite } from "../api/pluginAccounts";
import { fill, t } from "../locales";
import type { AccountAsked } from "../plugins/asking";
import { type Asking, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { mild, strong } from "./Rows";
import { plainToSee } from "./unseen";

function Site({ site }: { site: AccountSite }) {
  return (
    <li>
      <PathSaid at={site.host} />
      {site.named && <span className="text-soft"> ({plainToSee(site.named)})</span>}
      {site.is !== "same" && (
        <span
          className={`block leading-relaxed ${site.is === "other" ? "text-urgent" : "text-soft"}`}
        >
          {t(site.is === "other" ? "pluginAccountOther" : "pluginAccountPublished")}
        </span>
      )}
    </li>
  );
}

function Listed({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="mt-3">
      <p className="text-[12.5px] text-ink">{label}</p>
      <ul className="mt-1 space-y-1 text-[12.5px] text-ink">{children}</ul>
    </div>
  );
}

/** What signing in would give a plugin, before the browser opens, and the wait while it is open. */
export default function AccountAsking({ asked, question }: Asking<AccountAsked>) {
  const { ready, busy, trouble, no, yes } = useAnswer(question);
  const [leaving, setLeaving] = useState(false);

  const leave = () => {
    setLeaving(true);
    asked
      .leave()
      .catch(() => undefined)
      .finally(() => setLeaving(false));
  };

  return (
    <Modal
      title={fill("pluginAccountTitle", asked.plugin)}
      wide
      uncalled
      onClose={busy ? leave : no}
    >
      <p className="text-[13px] text-ink">
        <PathSaid at={asked.service} />
      </p>
      {busy ? (
        <p role="status" className="mt-3 text-[12.5px] leading-relaxed text-ink">
          {t("pluginAccountWaiting")}
        </p>
      ) : (
        <>
          <p className="mt-1.5 text-[12.5px] leading-relaxed text-ink">{t("pluginAccountHow")}</p>
          <p className="mt-1.5 text-[12.5px] leading-relaxed text-soft">
            {t(asked.asks ? "pluginAccountPowersAsked" : "pluginAccountPowers")}
          </p>
          <Listed label={t("pluginAccountSites")}>
            {asked.sites.map((one) => (
              <Site key={one.host} site={one} />
            ))}
          </Listed>
          {asked.scopes.length > 0 && (
            <Listed label={t("pluginAccountScopes")}>
              {asked.scopes.map((one) => (
                <li key={one}>
                  <PathSaid at={one} />
                </li>
              ))}
            </Listed>
          )}
          <p className="mt-3 text-[11.5px] leading-relaxed text-faint">{t("pluginAccountHere")}</p>
        </>
      )}
      <Trouble said={trouble} />
      <div className="mt-5 flex justify-end gap-2">
        <button
          type="button"
          className={mild}
          disabled={busy && leaving}
          onClick={busy ? leave : no}
        >
          {t(busy ? "pluginAccountLeave" : "pluginTargetsNo")}
        </button>
        {!busy && (
          <button type="button" className={strong} disabled={!ready} onClick={() => yes([])}>
            {t("pluginAccountYes")}
          </button>
        )}
      </div>
    </Modal>
  );
}
