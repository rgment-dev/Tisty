import { useEffect, useState } from "react";
import { type PluginAccount, pluginAccounts } from "../api/pluginAccounts";
import type { Kept } from "../api/pluginKeeping";
import { t } from "../locales";
import PathSaid from "./PathSaid";
import { Group, mild } from "./Rows";

interface Props {
  readonly id: string;
  readonly kept: Kept;
  readonly working: boolean;
  readonly onTake: (account: PluginAccount) => void;
}

/** The accounts the person signed in to for one plugin on this computer, each with its way out. */
export default function PluginAccounts({ id, kept, working, onTake }: Props) {
  const [all, setAll] = useState<readonly PluginAccount[] | null>([]);
  useEffect(() => {
    let here = true;
    pluginAccounts(id)
      .then((said) => here && setAll(said ?? []))
      .catch(() => here && setAll(null));
    return () => {
      here = false;
    };
  }, [id, kept]);

  if (all === null)
    return (
      <p role="alert" className="mt-3 text-[11.5px] text-urgent">
        {t("pluginAccountsTrouble")}
      </p>
    );
  if (all.length === 0) return null;
  return (
    <>
      <Group as="h4" label={t("pluginAccounts")} />
      <ul data-accounts>
        {all.map((one) => (
          <li
            key={one.name}
            className="flex items-start gap-3 border-b border-hair py-2 text-[11.5px]"
          >
            <span className="min-w-0 flex-1 text-ink">
              <PathSaid at={one.service} />
              <span className="block text-soft">
                {t("pluginAccountsGoesTo")} <PathSaid at={one.sites.join(", ")} />
              </span>
            </span>
            <button
              type="button"
              aria-label={`${t("pluginAccountsTake")}: ${one.service}`}
              onClick={() => onTake(one)}
              disabled={working}
              className={mild}
            >
              {t("pluginAccountsTake")}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}
