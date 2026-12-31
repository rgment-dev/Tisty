import { agentsNamed, agentsRoot } from "../agentsSync";
import type { OpenPlugin } from "../api/pluginOpened";
import type { Papers } from "../core";
import { trail } from "../folders";
import { agentsHidden, agentsKeys, pluginViewKey, rowKey, show, useHidden } from "../hiding";
import { fill, t } from "../locales";
import { type TypeRow, useRows } from "../plugins/calls/interface/rows";
import { viewNames, viewsOf } from "../plugins/kept/offered";
import { useHosted } from "../plugins/kept/opened";
import { settingAt } from "../settingsRows";
import { Band, Line, mild } from "./Rows";
import { Scope } from "./Zone";

interface Row {
  keys: string[];
  name: string;
  agents?: boolean;
}

export const hiddenRows = (
  hidden: readonly string[],
  papers: Papers,
  plugins: readonly OpenPlugin[] = [],
  rows: readonly TypeRow[] = [],
): Row[] => {
  // What a plugin that is not open now adds stays hidden, with no row, as a folder gone does.
  const views = new Map(
    viewsOf(plugins).map((shown) => [
      pluginViewKey(shown.plugin.id, shown.item.id),
      viewNames(shown).join(" · "),
    ]),
  );
  const root = agentsRoot(papers.folders)?.id ?? null;
  const types = new Map(rows.map((one) => [rowKey(one.kind), one.title]));
  const shelf = (key: string): Row | null => {
    const view = types.get(key) ?? views.get(key);
    if (view) return { keys: [key], name: view };
    const folder = papers.folders.find((one) => one.id === key && !one.away);
    if (!folder || folder.id === root) return null;
    return { keys: [key], name: trail(papers.folders, key) };
  };
  const drawn = hidden.map(shelf).filter((one): one is Row => one !== null);
  return agentsHidden(hidden, root)
    ? [{ keys: agentsKeys(root), name: agentsNamed(), agents: true }, ...drawn]
    : drawn;
};

interface Props {
  papers: Papers;
}

export default function HiddenFolders({ papers }: Readonly<Props>) {
  const rows = hiddenRows(useHidden(), papers, useHosted().plugins, useRows().rows);
  return (
    <div {...settingAt("hidden")}>
      <Band label={t("hiddenTitle")} tag={<Scope here />} />
      <p className="mb-1.5 text-[12.5px] leading-relaxed text-faint">{t("hiddenLead")}</p>
      <ul className="border-t border-hair" aria-label={t("hiddenTitle")}>
        {rows.length === 0 && (
          <li className="border-b border-hair py-2.5 text-[12.5px] text-faint">
            {t("hiddenNone")}
          </li>
        )}
        {rows.map((one) => (
          <li key={one.keys[0]}>
            <Line item title={one.name} which="hidden">
              <button
                type="button"
                onClick={() => show(...one.keys)}
                aria-label={fill("showAgainOne", one.name)}
                className={mild}
              >
                {t("showAgain")}
              </button>
            </Line>
          </li>
        ))}
      </ul>
    </div>
  );
}
