import { useCallback, useEffect, useState } from "react";
import {
  type EarlierSeen,
  type EarlierSheet,
  type EarlierShown,
  pluginEarlier,
  pluginEarlierLook,
  pluginEarlierYes,
} from "../api/pluginEarlier";
import { fill, t } from "../locales";
import { troubleOf } from "../plugins/kept/keeping";
import { LeftUndone, Trouble } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { SCRIPT_STATE } from "./PluginScripts";
import { Band, mild, strong } from "./Rows";
import { plainToSee } from "./unseen";

interface Place {
  readonly at: string;
  readonly texts: readonly string[];
}

const runsIn = (programs: readonly string[]) =>
  fill("pluginEarlierRuns", programs.map(plainToSee).join(", "));

function Files({ said, all }: Readonly<{ said: string; all: readonly Place[] }>) {
  if (all.length === 0) return null;
  return (
    <div className="mt-1.5">
      <p>{said}</p>
      <ul>
        {all.map(({ at, texts }) => (
          <li key={at}>
            <p className="text-ink">
              <PathSaid at={at} />
            </p>
            {[...new Set(texts)].map((text) => (
              <pre
                key={text}
                className="mt-0.5 max-h-40 overflow-auto whitespace-pre-wrap font-mono text-[11.5px] leading-relaxed [overflow-wrap:anywhere]"
              >
                {text.split("\n").map(plainToSee).join("\n")}
              </pre>
            ))}
          </li>
        ))}
      </ul>
    </div>
  );
}

function What({ one }: Readonly<{ one: EarlierShown }>) {
  const { name, distro, gone, programs, files, returns, unread } = one;
  return (
    <div className="mt-3 rounded-[10px] border border-hair px-3 py-2.5 text-[12.5px] leading-relaxed text-soft">
      <p className="font-medium text-ink">
        <PathSaid at={name} />
      </p>
      {programs.length > 0 && <p>{runsIn(programs)}</p>}
      {distro && (
        <p>{fill(gone ? "pluginEarlierDistroGone" : "pluginEarlierDistro", plainToSee(distro))}</p>
      )}
      <Files
        said={t("pluginEarlierFiles")}
        all={files.map(({ at, commands }) => ({ at, texts: commands }))}
      />
      {unread && <p className="text-hue-amber">{t("pluginEarlierUnread")}</p>}
      <Files
        said={t("pluginEarlierReturns")}
        all={[...new Set(returns.map(({ at }) => at))].map((at) => ({
          at,
          texts: returns.filter((one) => one.at === at).map(({ raw }) => raw),
        }))}
      />
    </div>
  );
}

function Taking({ sheet, onClose }: Readonly<{ sheet: EarlierSheet; onClose: () => void }>) {
  const [busy, setBusy] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const [left, setLeft] = useState<readonly string[]>();
  if (left) return <LeftUndone places={left} why={t("pluginEarlierLeft")} onClose={onClose} />;
  const take = () => {
    setBusy(true);
    pluginEarlierYes(sheet.ticket)
      .then((all) => (all.length > 0 ? setLeft(all) : onClose()))
      .catch((problem) => setTrouble(troubleOf(problem)))
      .finally(() => setBusy(false));
  };
  return (
    <Modal title={t("pluginEarlierTitle")} wide onClose={busy ? () => undefined : onClose}>
      <div className="max-h-[65vh] overflow-auto">
        <p className="text-[12.5px] leading-relaxed text-soft">{t("pluginEarlierGoes")}</p>
        <What one={sheet.script} />
      </div>
      <Trouble said={trouble} />
      <div className="mt-5 flex justify-end gap-2">
        <button type="button" className={trouble ? strong : mild} disabled={busy} onClick={onClose}>
          {t(trouble ? "close" : "pluginEarlierNo")}
        </button>
        {!trouble && (
          <button type="button" className={strong} disabled={busy} onClick={take}>
            {t("pluginEarlierYes")}
          </button>
        )}
      </div>
    </Modal>
  );
}

/** The scripts that hang from no plugin, since nobody kept which one asked for each. Only the person takes them back. */
export default function PluginEarlier() {
  const [all, setAll] = useState<readonly EarlierSeen[]>([]);
  const [sheet, setSheet] = useState<EarlierSheet>();
  const [trouble, setTrouble] = useState<string>();
  const look = useCallback(
    () =>
      void pluginEarlier()
        .then((found) => setAll(found ?? []))
        .catch(() => setAll([])),
    [],
  );
  useEffect(look, [look]);
  const ask = (earlier: string) => {
    setTrouble(undefined);
    pluginEarlierLook(earlier)
      .then(setSheet)
      .catch((problem) => {
        setTrouble(troubleOf(problem));
        look();
      });
  };
  if (all.length === 0) return null;
  return (
    <section aria-label={t("pluginEarlier")} className="mt-10" data-earlier>
      <Band label={t("pluginEarlier")} />
      <p className="-mt-1 mb-3 ml-1 text-[12.5px] leading-snug text-faint">
        {t("pluginEarlierWhose")}
      </p>
      <ul>
        {all.map((one) => (
          <li
            key={one.earlier}
            className="flex items-start gap-3 border-b border-hair py-2 text-[11.5px]"
          >
            <span className="min-w-0 flex-1">
              <PathSaid at={one.name} />
              <span className="block text-faint">
                {[t(SCRIPT_STATE[one.state]), one.distro && plainToSee(one.distro)]
                  .filter(Boolean)
                  .join(" · ")}
              </span>
              {one.programs.length > 0 && (
                <span className="block text-faint">{runsIn(one.programs)}</span>
              )}
            </span>
            <button
              type="button"
              aria-label={`${t("pluginApprovedTake")}: ${plainToSee(one.name)}`}
              onClick={() => ask(one.earlier)}
              className={mild}
            >
              {t("pluginApprovedTake")}
            </button>
          </li>
        ))}
      </ul>
      <Trouble said={trouble} />
      {sheet && (
        <Taking
          sheet={sheet}
          onClose={() => {
            setSheet(undefined);
            look();
          }}
        />
      )}
    </section>
  );
}
