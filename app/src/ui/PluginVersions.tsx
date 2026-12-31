import { useEffect, useState } from "react";
import type { Kept } from "../api/pluginKeeping";
import { pluginHistoryKept, type VersionsKept, type VersionsOf } from "../api/plugins";
import { PLUGIN_API_NEXT } from "../featureFlags";
import { weigh } from "../format";
import { fill, perCount, t } from "../locales";
import { sure } from "../sure";
import { Group, mild } from "./Rows";

const AT_FIRST = 6;

interface Props {
  readonly id: string;
  readonly kept: Kept;
  readonly working: boolean;
  readonly onLetGo: (doc: string | null) => void;
}

const titled = (one: VersionsOf) => one.title ?? t("untitledDoc");

const saidOf = (one: VersionsOf) =>
  [
    ...(one.versions > 0 ? [perCount("pluginVersionsMany", one.versions)] : []),
    ...(one.named > 0 ? [perCount("pluginVersionsNamed", one.named)] : []),
    ...(one.bytes > 0 ? [weigh(one.bytes)] : []),
    ...(one.each ? [t("pluginVersionsEach")] : []),
  ].join(" · ");

/** The versions of the person's documents one plugin has kept, and the way to take them out. */
export default function PluginVersions({ id, kept, working, onLetGo }: Props) {
  const [all, setAll] = useState<VersionsKept | null>(null);
  const [whole, setWhole] = useState(false);
  useEffect(() => {
    if (!PLUGIN_API_NEXT) return;
    let here = true;
    pluginHistoryKept(id)
      .then((now) => here && setAll(now))
      .catch(() => here && setAll(null));
    return () => {
      here = false;
    };
  }, [id, kept]);

  if (!all || all.docs.length === 0) return null;
  const letGo = async (doc: VersionsOf | null) => {
    const said = doc ? fill("pluginVersionsSure", titled(doc)) : t("pluginVersionsSureAll");
    if (await sure(said, { yes: t("pluginVersionsLetGo"), no: t("cancel") }))
      onLetGo(doc?.id ?? null);
  };
  const holding = all.docs.filter((one) => one.versions > 0);
  const shown = whole ? all.docs : all.docs.slice(0, AT_FIRST);
  const more = all.docs.length - shown.length;
  return (
    <div data-versions={id}>
      <Group as="h4" label={t("pluginVersions")} />
      <p className="text-[11.5px] leading-snug text-faint">
        {fill("pluginVersionsRoom", weigh(all.bytes), weigh(all.most))}{" "}
        {perCount("pluginVersionsWhy", all.days)}
      </p>
      <ul>
        {shown.map((one) => (
          <li
            key={one.id}
            className="flex items-start gap-3 border-b border-hair py-2 text-[11.5px]"
          >
            <span className="min-w-0 flex-1">
              <span className="block truncate text-[12.5px] text-ink">{titled(one)}</span>
              <span className="block text-faint">{saidOf(one)}</span>
            </span>
            {one.versions > 0 && (
              <button
                type="button"
                aria-label={`${t("pluginVersionsLetGo")}: ${titled(one)}`}
                onClick={() => void letGo(one)}
                disabled={working}
                className={`shrink-0 ${mild}`}
              >
                {t("pluginVersionsLetGo")}
              </button>
            )}
          </li>
        ))}
      </ul>
      <div className="mt-2 flex gap-2">
        {more > 0 && (
          <button type="button" onClick={() => setWhole(true)} className={mild}>
            {perCount("pluginVersionsMore", more)}
          </button>
        )}
        {holding.length > 1 && (
          <button
            type="button"
            onClick={() => void letGo(null)}
            disabled={working}
            className={mild}
          >
            {t("pluginVersionsLetGoAll")}
          </button>
        )}
      </div>
    </div>
  );
}
