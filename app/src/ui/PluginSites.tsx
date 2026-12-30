import { useEffect, useState } from "react";
import type { Kept } from "../api/pluginKeeping";
import { pluginSites } from "../api/plugins";
import { t } from "../locales";
import { Group, mild } from "./Rows";
import { plainToSee } from "./unseen";

interface Props {
  readonly id: string;
  readonly kept: Kept;
  readonly working: boolean;
  readonly onTake: (site: string) => void;
}

/** The sites whose links the person lets one plugin open without asking, each with its way back. */
export default function PluginSites({ id, kept, working, onTake }: Props) {
  const [sites, setSites] = useState<readonly string[]>([]);
  useEffect(() => {
    let here = true;
    pluginSites(id)
      .then((all) => here && setSites(all ?? []))
      .catch(() => here && setSites([]));
    return () => {
      here = false;
    };
  }, [id, kept]);

  if (sites.length === 0) return null;
  return (
    <>
      <Group as="h4" label={t("pluginSites")} />
      <ul data-sites>
        {sites.map((site) => (
          <li
            key={site}
            className="flex items-start gap-3 border-b border-hair py-2 text-[11.5px] text-ink"
          >
            <bdi className="min-w-0 flex-1 [overflow-wrap:anywhere]">{plainToSee(site)}</bdi>
            <button
              type="button"
              aria-label={`${t("pluginApprovedTake")}: ${plainToSee(site)}`}
              onClick={() => onTake(site)}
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
