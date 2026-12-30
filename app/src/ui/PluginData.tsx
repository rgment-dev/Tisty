import { useEffect, useState } from "react";
import { type DataKept, type DataPart, type Kept, pluginData } from "../api/pluginKeeping";
import { PLUGIN_API_NEXT } from "../featureFlags";
import { weigh } from "../format";
import { fill, t, told } from "../locales";
import { sure } from "../sure";
import { Group, mild } from "./Rows";

interface Props {
  readonly id: string;
  readonly name: string;
  readonly kept: Kept;
  readonly working: boolean;
  readonly onClear: (part: DataPart) => void;
}

// The question before it is removed tells the whole of it, so this one does too.
const farRoom = ({ synced, taken: counts, most }: DataKept) =>
  counts === synced.bytes
    ? fill("pluginDataMost", weigh(counts), weigh(most))
    : told("pluginDataCounts", {
        name: weigh(synced.bytes),
        counts: weigh(counts),
        most: weigh(most),
      });

/** What a plugin saved here and for every computer, with how much room it takes and a way to let go of it. */
export default function PluginData({ id, name, kept, working, onClear }: Props) {
  const [data, setData] = useState<DataKept | null>(null);
  useEffect(() => {
    if (!PLUGIN_API_NEXT) return;
    let here = true;
    pluginData(id)
      .then((now) => here && setData(now))
      .catch(() => here && setData(null));
    return () => {
      here = false;
    };
  }, [id, kept]);

  if (!data) return null;
  const rows = [
    {
      part: "here",
      said: t("pluginDataHere"),
      keys: data.here.keys,
      room: weigh(data.here.bytes),
      asks: "pluginDataClearHere",
    },
    {
      part: "synced",
      said: t("pluginDataAll"),
      keys: data.synced.keys,
      room: farRoom(data),
      asks: "pluginDataClearAll",
    },
    {
      part: "byHand",
      said: t("pluginDataByHand"),
      keys: data.byHand.keys,
      room: weigh(data.byHand.bytes),
      asks: "pluginDataClearByHand",
    },
  ] as const;
  const some = rows.filter((one) => one.keys > 0);
  if (some.length === 0) return null;
  const clear = async (one: (typeof rows)[number]) => {
    if (await sure(fill(one.asks, name), { yes: t("pluginDataClear"), no: t("cancel") }))
      onClear(one.part);
  };
  return (
    <>
      <Group as="h4" label={t("pluginData")} />
      <ul data-kept>
        {some.map((one) => (
          <li
            key={one.said}
            className="flex items-center gap-3 border-b border-hair py-2 text-[12.5px]"
          >
            <span className="min-w-0 flex-1">
              {one.said}
              <span className="block text-[11.5px] text-faint">{one.room}</span>
            </span>
            <button
              type="button"
              aria-label={`${t("pluginDataClear")}: ${one.said}`}
              onClick={() => void clear(one)}
              disabled={working}
              className={mild}
            >
              {t("pluginDataClear")}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}
