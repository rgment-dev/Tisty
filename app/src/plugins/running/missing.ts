import { useEffect, useState } from "react";
import { type Asked, type Kept, pluginKept, pluginsListed } from "../../api/pluginKeeping";
import type { FolderPlace } from "../kept/folders";
import { shutFor } from "../kept/keeping";
import { MERMAID } from "../kept/offered";
import { openPlugins, useHosted } from "../kept/opened";

/** What nobody open draws: the documents of a type, a folder of Tisty's own, or the blocks of a diagram. */
export type Undrawn = { readonly kind: string } | { readonly folder: FolderPlace } | "diagrams";

const given = ({ row }: Kept, permission: RegExp): Asked[] =>
  [...row.granted, ...row.off].filter((one) => permission.test(one.id));

const reaches = ({ reach }: Asked, kind: string): boolean =>
  reach === kind || (typeof reach === "object" && "type" in reach && reach.type === kind);

// A package that is no longer the one approved says nothing of itself, so what the person gave it says what it drew.
export const drew = (kept: Kept, undrawn: Undrawn): boolean => {
  const adds = kept.package?.contributes;
  if (undrawn === "diagrams")
    return adds
      ? adds.blocks.some((one) => one.language === MERMAID)
      : given(kept, /^ui\.blocks$/).length > 0;
  if ("folder" in undrawn)
    return adds
      ? (adds.trees ?? []).some((one) => one.root === undrawn.folder)
      : given(kept, /^ui\.trees$/).length > 0;
  const { kind } = undrawn;
  return adds
    ? (adds.sheets ?? []).some((one) => one.kind === kind)
    : given(kept, /^ui\.sheets(-others)?$/).some((one) => reaches(one, kind));
};

/** The one installed that would draw it and that something keeps shut, the one chosen for the diagrams first, never one the person turned off or does not have. */
export async function missingFor(undrawn: Undrawn): Promise<Kept | null> {
  const { plugins, mermaid } = await pluginsListed();
  const chosen = undrawn === "diagrams" ? mermaid : null;
  const chosenFirst = [...plugins].sort((a, b) => +(b.id === chosen) - +(a.id === chosen));
  for (const { id } of chosenFirst) {
    if (openPlugins().some((one) => one.id === id)) continue;
    const kept = await pluginKept(id).catch(() => null);
    if (!kept || kept.row.turnedOff) continue;
    if (shutFor(kept.row, kept.paused).length > 0 && drew(kept, undrawn)) return kept;
  }
  return null;
}

/** Read anew each time the list of open plugins changes; nothing is asked while there is nothing to draw. */
export function useMissing(undrawn: Undrawn | null): Kept | null {
  const { plugins, loaded } = useHosted();
  const [missing, setMissing] = useState<Kept | null>(null);
  const asked = undrawn && JSON.stringify(undrawn);
  useEffect(() => {
    setMissing(null);
    if (!loaded || !asked) return;
    let here = true;
    void missingFor(JSON.parse(asked) as Undrawn)
      .catch(() => null)
      .then((found) => here && setMissing(found));
    return () => {
      here = false;
    };
  }, [asked, plugins, loaded]);
  return missing;
}
