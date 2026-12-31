import { useEffect, useState } from "react";
import { type GivenSite, pluginGivenSites } from "../api/pluginGivenSites";
import type { Kept } from "../api/pluginKeeping";
import { t } from "../locales";
import PathSaid from "./PathSaid";
import { Group, mild } from "./Rows";

interface Props {
  readonly id: string;
  readonly kept: Kept;
  readonly working: boolean;
  readonly onTake: (site: string) => void;
}

/** The sites the person gave one plugin to connect to from this computer, each with its way back. */
export default function PluginGivenSites({ id, kept, working, onTake }: Props) {
  const [all, setAll] = useState<readonly GivenSite[] | null>([]);
  useEffect(() => {
    let here = true;
    pluginGivenSites(id)
      .then((said) => here && setAll(said ?? []))
      .catch(() => here && setAll(null));
    return () => {
      here = false;
    };
  }, [id, kept]);

  if (all === null)
    return (
      <p role="alert" className="mt-3 text-[11.5px] text-urgent">
        {t("pluginGivenSitesTrouble")}
      </p>
    );
  if (all.length === 0) return null;
  return (
    <>
      <Group as="h4" label={t("pluginGivenSites")} />
      <ul data-given-sites>
        {all.map((one) => (
          <li
            key={one.site}
            className="flex items-start gap-3 border-b border-hair py-2 text-[11.5px]"
          >
            <span className="min-w-0 flex-1 text-ink">
              <PathSaid at={one.site} />
              {one.local && <span className="block text-soft">{t("pluginGivenSitesAtHome")}</span>}
            </span>
            <button
              type="button"
              aria-label={`${t("pluginApprovedTake")}: ${one.site}`}
              onClick={() => onTake(one.site)}
              disabled={working}
              className={mild}
            >
              {t("pluginApprovedTake")}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}
