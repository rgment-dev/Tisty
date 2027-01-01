import { type ReactElement, useRef, useState } from "react";
import { pluginAsides } from "../api/pluginAside";
import { pluginData, pluginStaying } from "../api/pluginKeeping";
import { pluginScriptsRunning } from "../api/pluginScripts";
import { PLUGIN_API_NEXT } from "../featureFlags";
import { weigh } from "../format";
import { fill, perCount, t } from "../locales";
import { sure } from "../sure";
import { Ticked } from "./MendAsk";
import Modal from "./Modal";
import { mild, risky } from "./Rows";

/** What the person has to know of before it goes, besides what always goes with it. */
interface Told {
  readonly synced: number;
  readonly byHand: number;
  readonly versions: number;
  readonly unsaved: number;
  readonly proposed: number;
  /** What it took out of the files of the person and is not back. */
  readonly asides: number;
  readonly calls: number;
  /** Those of other programs that stop with it. */
  readonly scripts: number;
}

interface Asked extends Told {
  readonly name: string;
  readonly back: boolean;
  readonly answer: (said: Said | null) => void;
}

/** The person's yes, with whether what the plugin saved for their other computers goes too. */
export interface Said {
  readonly everywhere: boolean;
}

interface Whom {
  readonly id: string;
  readonly name: string;
  /** Whether it can be installed again whenever they want. */
  readonly back: boolean;
}

/** Whether all it left could be read, and what it is. */
const toldOf = async (id: string): Promise<{ read: boolean; told: Told }> => {
  const [data, staying, asides, scripts] = await Promise.allSettled([
    pluginData(id),
    pluginStaying(id),
    pluginAsides(id),
    pluginScriptsRunning(id, "all"),
  ]);
  const kept = data.status === "fulfilled" ? data.value : null;
  const stays = staying.status === "fulfilled" ? staying.value : null;
  return {
    read: [data, staying, asides, scripts].every((one) => one.status === "fulfilled"),
    told: {
      synced: kept?.synced.bytes ?? 0,
      byHand: kept?.byHand.bytes ?? 0,
      versions: stays?.versions ?? 0,
      unsaved: stays?.unsaved ?? 0,
      proposed: stays?.proposed ?? 0,
      asides: asides.status === "fulfilled" ? (asides.value ?? []).length : 0,
      calls: stays?.calls ?? 0,
      scripts: scripts.status === "fulfilled" ? scripts.value : 0,
    },
  };
};

/** Asks before a plugin is removed: in a dialog of its own only when something of it stays. */
export function useRemoving(): {
  ask: (whom: Whom) => Promise<Said | null>;
  dialog: ReactElement | null;
} {
  const [asked, setAsked] = useState<Asked | null>(null);
  const ask = async ({ id, name, back }: Whom) => {
    const now = PLUGIN_API_NEXT ? await toldOf(id) : null;
    if (now && Object.values(now.told).some((some) => some > 0)) {
      return new Promise<Said | null>((done) => {
        const answer = (said: Said | null) => {
          setAsked(null);
          done(said);
        };
        setAsked({ name, back, ...now.told, answer });
      });
    }
    // With no word of what stays, only what goes from here is promised.
    const said =
      now?.read === false
        ? `${fill("pluginRemoveTitle", name)} ${t("pluginRemoveHere")}`
        : fill("pluginRemoveSure", name);
    const whole = back ? `${said} ${t("pluginRemoveBack")}` : said;
    const yes = await sure(whole, { yes: t("pluginRemove"), no: t("cancel") });
    return yes ? { everywhere: false } : null;
  };
  return { ask, dialog: asked && <Removing {...asked} /> };
}

function Removing({ name, back, answer, ...told }: Asked) {
  const { synced, byHand, versions, unsaved, proposed, asides, calls, scripts } = told;
  const [everywhere, setEverywhere] = useState(false);
  const cancel = useRef<HTMLButtonElement>(null);
  return (
    <Modal
      title={fill("pluginRemoveTitle", name)}
      onClose={() => answer(null)}
      first={cancel}
      foot={
        <div className="flex justify-end gap-2">
          <button ref={cancel} type="button" onClick={() => answer(null)} className={mild}>
            {t("cancel")}
          </button>
          <button type="button" onClick={() => answer({ everywhere })} className={risky}>
            {t("pluginRemove")}
          </button>
        </div>
      }
    >
      <div className="flex flex-col gap-4 text-[12.5px]">
        <p className="text-[13px] leading-relaxed">
          {t("pluginRemoveHere")}
          {back && ` ${t("pluginRemoveBack")}`}
        </p>
        {synced > 0 && (
          <Ticked on={everywhere} onTurn={setEverywhere} label={t("pluginRemoveAll")}>
            {fill("pluginRemoveAllWhy", weigh(synced))}
          </Ticked>
        )}
        {scripts > 0 && (
          <p className="leading-relaxed text-soft">{perCount("pluginRemoveScripts", scripts)}</p>
        )}
        {versions > 0 && (
          <p className="leading-relaxed text-soft">{perCount("pluginRemoveVersions", versions)}</p>
        )}
        {unsaved > 0 && (
          <p className="leading-relaxed text-soft">{perCount("pluginRemoveUnsaved", unsaved)}</p>
        )}
        {proposed > 0 && (
          <p className="leading-relaxed text-soft">{perCount("pluginRemoveProposed", proposed)}</p>
        )}
        {asides > 0 && <p className="leading-relaxed text-soft">{t("pluginRemoveAsides")}</p>}
        {calls > 0 && (
          <p className="leading-relaxed text-soft">{perCount("pluginRemoveCalls", calls)}</p>
        )}
        {byHand > 0 && (
          <p className="leading-relaxed text-soft">{fill("pluginRemoveByHand", weigh(byHand))}</p>
        )}
      </div>
    </Modal>
  );
}
