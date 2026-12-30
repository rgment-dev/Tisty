import { useEffect, useState } from "react";
import { type DrawerWay, pluginDrawers } from "../api/pluginDrawers";
import type { OpenPlugin } from "../api/pluginOpened";
import { fill } from "../locales";
import DrawerRow from "./DrawerRow";

interface Props {
  readonly plugins: readonly OpenPlugin[];
  readonly working: boolean;
  readonly onPick: (language: string, id: string | null) => void;
}

const NONE: readonly DrawerWay[] = [];

/** Who draws the blocks of each language that a plugin offers to draw: nobody, until the person says who. */
export default function BlockDrawers({ plugins, working, onPick }: Props) {
  const [ways, setWays] = useState(NONE);
  // biome-ignore lint/correctness/useExhaustiveDependencies: what they offer, and who was chosen, is read again with them
  useEffect(() => {
    let here = true;
    void pluginDrawers()
      .catch(() => NONE)
      .then((all) => here && setWays(all ?? NONE));
    return () => {
      here = false;
    };
  }, [plugins]);
  const named = (id: string) => ({ id, name: plugins.find((one) => one.id === id)?.name ?? id });
  return ways.map(({ language, plugin, offered }) => (
    <DrawerRow
      key={language}
      title={fill("pluginBlocksOf", language)}
      value={plugin ?? ""}
      offered={offered.map(named)}
      nobody
      working={working}
      onPick={(id) => onPick(language, id)}
    />
  ));
}
