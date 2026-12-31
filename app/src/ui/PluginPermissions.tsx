import { useEffect, useRef, useState } from "react";
import type { Asked, Places, Row } from "../api/pluginKeeping";
import { t } from "../locales";
import { allowing, canSaid, leavingBy, mustPick, warningFor } from "../plugins/kept/keeping";
import Modal from "./Modal";
import PluginAsked, { PluginMayLeave, PluginWarned } from "./PluginAsked";
import PluginTerms from "./PluginTerms";
import { Group, Knob, mild, strong } from "./Rows";

export interface Pointed {
  /** Its id, or its key when the plugin asks for the same more than once. */
  readonly permission: string;
}

interface Props {
  readonly row: Row;
  readonly places: Places | null;
  readonly working: boolean;
  readonly pointed: Pointed | null;
  readonly onTurn: (asked: Asked, on: boolean) => void;
}

export default function PluginPermissions({ row, places, working, pointed, onTurn }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const marked =
    pointed && row.off.find((one) => [one.key, one.id].includes(pointed.permission))?.key;
  const granted = row.granted.filter((one) => !one.delicate);
  const delicate = [row.granted, row.off].flatMap((all) =>
    all.filter((one) => one.delicate).map((asked) => ({ asked, on: all === row.granted })),
  );
  useEffect(() => {
    if (!pointed || !marked) return;
    const at = box.current?.querySelector<HTMLElement>("[data-pointed]");
    at?.scrollIntoView({ block: "center" });
    at?.querySelector<HTMLElement>("[role=switch]")?.focus({ preventScroll: true });
  }, [pointed, marked]);
  return (
    <div ref={box}>
      <TurnedOff
        title={t("pluginAsksRequired")}
        all={row.off.filter((one) => one.required)}
        working={working}
        marked={marked}
        onTurn={onTurn}
      />
      {granted.length > 0 && (
        <>
          <Group as="h4" label={t("pluginGranted")} />
          <ul>
            {granted.map((asked) => (
              <Turned
                key={asked.key}
                asked={asked}
                on
                places={places}
                working={working}
                onTurn={onTurn}
              />
            ))}
          </ul>
        </>
      )}
      <TurnedOff
        title={t("pluginOffered")}
        all={row.off.filter((one) => !one.required && !one.delicate)}
        working={working}
        marked={marked}
        onTurn={onTurn}
      />
      {delicate.length > 0 && (
        <>
          <Group as="h4" label={t("pluginDelicate")} />
          <p className="text-[11.5px] text-faint">{t("pluginDelicateWhy")}</p>
          <ul data-delicate>
            {delicate.map(({ asked, on }) => (
              <Turned
                key={asked.key}
                asked={asked}
                on={on}
                places={places}
                working={working}
                pointed={asked.key === marked}
                onTurn={onTurn}
              />
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

interface TurnedOffProps {
  title: string;
  all: Asked[];
  working: boolean;
  marked?: string | null;
  onTurn: (asked: Asked, on: boolean) => void;
}

function TurnedOff({ title, all, working, marked, onTurn }: TurnedOffProps) {
  if (all.length === 0) return null;
  return (
    <>
      <Group as="h4" label={title} />
      <ul>
        {all.map((asked) => (
          <Turned
            key={asked.key}
            asked={asked}
            on={false}
            working={working}
            pointed={asked.key === marked}
            onTurn={onTurn}
          />
        ))}
      </ul>
    </>
  );
}

interface TurnedProps {
  asked: Asked;
  on: boolean;
  places?: Places | null;
  working: boolean;
  pointed?: boolean;
  onTurn: (asked: Asked, on: boolean) => void;
}

function Turned({ asked, on, places, working, pointed, onTurn }: TurnedProps) {
  return (
    <PluginAsked asked={asked} places={places} pointed={pointed}>
      <Needed asked={asked} />
      <Knob on={on} label={canSaid(asked)} disabled={working} onPress={() => onTurn(asked, !on)} />
    </PluginAsked>
  );
}

function Needed({ asked }: { asked: Asked }) {
  if (!asked.required && !asked.unasked) return null;
  return (
    <span className="shrink-0 text-[11.5px] text-faint">
      {t(asked.required ? "pluginRequired" : "pluginUnasked")}
    </span>
  );
}

interface AllowingProps {
  row: Row;
  asked: Asked;
  places: Places | null;
  onClose: () => void;
  onAllow: (read: boolean, within?: string) => void;
}

export function Allowing({ row, asked, places, onClose, onAllow }: AllowingProps) {
  const warning = warningFor(row.official, asked);
  const [read, setRead] = useState(false);
  const [picked, setPicked] = useState<string>();
  const leaves = leavingBy([...row.granted, asked]);
  const ready = (!warning || read) && (!mustPick(asked) || Boolean(picked));
  return (
    <Modal title={allowing(row.name, asked.id)} onClose={onClose}>
      <ul>
        <PluginAsked asked={asked} places={places} picked={picked} onPick={setPicked} titled />
      </ul>
      {leaves.map(({ said }) => (
        <PluginMayLeave key={said} said={said} />
      ))}
      {warning && <PluginWarned warning={warning} read={read} onRead={setRead} />}
      <div className="mt-5 flex items-center justify-end gap-2">
        {warning && (
          <span className="min-w-0 flex-1">
            <PluginTerms />
          </span>
        )}
        <button type="button" onClick={onClose} className={mild}>
          {t("cancel")}
        </button>
        <button
          type="button"
          onClick={() => onAllow(Boolean(warning) && read, picked)}
          disabled={!ready}
          className={strong}
        >
          {t("pluginAllow")}
        </button>
      </div>
    </Modal>
  );
}
