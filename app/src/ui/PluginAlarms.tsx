import { useEffect, useState } from "react";
import {
  type PluginAlarm,
  type PluginAlarmList,
  pluginAlarms,
  pluginAlarmTurn,
} from "../api/pluginAlarms";
import type { Kept } from "../api/pluginKeeping";
import { PLUGIN_API_NEXT } from "../featureFlags";
import { everySo, shortStamp } from "../format";
import { fill, t } from "../locales";
import { Group, Knob } from "./Rows";

interface Props {
  readonly id: string;
  readonly kept: Kept;
  readonly working: boolean;
  readonly onFailed: (problem: unknown) => void;
}

const NONE: PluginAlarmList = { alarms: [], lost: false };

const whenOf = ({ off, every, next }: PluginAlarm): string =>
  [
    every && everySo(every.count, every.unit),
    off ? t("pluginAlarmOff") : next && fill("pluginAlarmNext", shortStamp(next)),
  ]
    .filter(Boolean)
    .join(" · ");

/** When a plugin asked Tisty to wake it, each with its switch. */
export default function PluginAlarms({ id, kept, working, onFailed }: Props) {
  const [{ alarms, lost }, setListed] = useState<PluginAlarmList>(NONE);
  const [busy, setBusy] = useState(false);
  const may = kept.row.granted.some((one) => one.id === "clock.own");
  useEffect(() => {
    if (!PLUGIN_API_NEXT || !may) return;
    let here = true;
    pluginAlarms(id)
      .then((all) => here && setListed(all))
      .catch(() => here && setListed(NONE));
    return () => {
      here = false;
    };
  }, [id, kept, may]);

  if (!may || (alarms.length === 0 && !lost)) return null;
  const turn = (one: PluginAlarm) => {
    setBusy(true);
    void pluginAlarmTurn(id, one.alarm, !one.off)
      .then(setListed)
      .catch(onFailed)
      .finally(() => setBusy(false));
  };
  return (
    <>
      <Group as="h4" label={t("pluginAlarms")} />
      {lost && (
        <p role="status" className="pt-2 text-[11.5px] leading-relaxed text-hue-amber">
          {t("pluginAlarmsLost")}
        </p>
      )}
      <ul data-alarms>
        {alarms.map((one) => (
          <li key={one.alarm} className="flex items-center gap-3 border-b border-hair py-2">
            <span className="min-w-0 flex-1">
              <span className="block truncate text-[12.5px]">{one.said}</span>
              <span className="block text-[11.5px] text-faint">{whenOf(one)}</span>
            </span>
            <Knob
              on={!one.off}
              label={one.said}
              disabled={working || busy}
              onPress={() => turn(one)}
            />
          </li>
        ))}
      </ul>
    </>
  );
}
