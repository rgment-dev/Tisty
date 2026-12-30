import type { OpenPlugin } from "../api/pluginOpened";
import { PLUGIN_API_NEXT } from "../featureFlags";
import { t } from "../locales";
import DrawerRow from "./DrawerRow";
import { blocksOf, DIAGRAMS_PLUGIN, MERMAID } from "./host";

interface Props {
  readonly plugins: readonly OpenPlugin[];
  readonly working: boolean;
  readonly onPick: (id: string | null) => void;
}

// Asked while a plugin that is not Tisty's own may draw them. Without Tisty's own open, nobody is one to choose.
export default function MermaidPicker({ plugins, working, onPick }: Props) {
  const able = plugins.filter((one) => one.drawsMermaid);
  const drawing = blocksOf(plugins).find((one) => one.item.language === MERMAID)?.plugin.id;
  const own = able.some((one) => one.id === DIAGRAMS_PLUGIN);
  if (able.length <= (own ? 1 : 0)) return null;
  const chosen = able.find((one) => one.id === drawing);
  const leavesCode = PLUGIN_API_NEXT && chosen !== undefined && !chosen.lentEverywhere;
  return (
    <DrawerRow
      title={t("pluginMermaid")}
      value={drawing ?? ""}
      offered={able}
      nobody={!own || !drawing}
      note={leavesCode ? t("pluginMermaidClosed") : undefined}
      working={working}
      onPick={onPick}
    />
  );
}
