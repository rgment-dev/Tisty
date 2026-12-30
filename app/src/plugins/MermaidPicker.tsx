import type { OpenPlugin } from "../api/pluginOpened";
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
  const by = able.find((one) => one.id === drawing)?.provenance;
  return (
    <DrawerRow
      title={t("pluginMermaid")}
      value={drawing ?? ""}
      offered={able}
      nobody={!own || !drawing}
      note={by === "loose" || by === "listed" ? t("pluginMermaidClosed") : undefined}
      working={working}
      onPick={onPick}
    />
  );
}
