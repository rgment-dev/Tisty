import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { FolderWay, Named } from "../api/pluginFolders";
import { fill, t } from "../locales";
import { type Pick, pickFolder, seeFolderWays, useFolderWays } from "../plugins/kept/folderWays";
import { saidPlainly } from "../refusal";
import type { Word as Heard } from "./Card";
import Menu, { type Choice } from "./Menu";
import type { Anchor } from "./menuKeys";
import { mild } from "./Rows";
import SettingsBand from "./SettingsBand";

const TISTY = "";
// No plugin can be named so.
const ABOVE = "/above";
// From here on, a list of folders is quicker sought than walked.
const FIND_FROM = 8;
const ROW_TALL = 32;
const FIND_TALL = 48;
const MENU_GAP = 4;
const MENU_EDGES = 24;
const MENU_TALLEST = 320;

const pickOf = (value: string): Pick =>
  value === ABOVE ? { follow: true } : { plugin: value || null };

interface LineProps {
  readonly way: FolderWay;
  readonly offered: readonly Named[];
  readonly onPick: (folder: string, pick: Pick) => void;
}

function Line({ way, offered, onPick }: LineProps) {
  const { by, above } = way;
  return (
    <li className="border-b border-hair py-2.5">
      <label data-line="" data-item="" className="flex items-center gap-4 text-[13px] font-medium">
        <span className="min-w-0 flex-1 break-words">{way.name}</span>
        <select
          value={by?.id ?? TISTY}
          onChange={(event) => onPick(way.folder, pickOf(event.target.value))}
          className="w-44 min-w-0 rounded-[10px] border border-line bg-bg px-2 py-1 text-[12.5px] font-normal"
        >
          {above && <option value={ABOVE}>{fill("pluginFolderAs", above.name)}</option>}
          <option value={TISTY}>{t("pluginFolderTisty")}</option>
          {offered.map((one) => (
            <option key={one.id} value={one.id}>
              {one.name}
            </option>
          ))}
          {by?.asleep && <option value={by.id}>{fill("pluginFolderOff", by.name)}</option>}
        </select>
      </label>
      {by?.asleep && (
        <p className="mt-0.5 text-[11.5px] text-faint">{fill("pluginFolderAsleep", by.name)}</p>
      )}
    </li>
  );
}

interface Props {
  readonly fail: (word?: Heard) => void;
  /** Grows when a plugin came, went or changed. */
  readonly turn?: number;
}

export default function PluginFolders({ fail, turn }: Props) {
  const { offered, chosen, free } = useFolderWays();
  const [picking, setPicking] = useState(false);
  const [at, setAt] = useState<Anchor | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const room = useRef<HTMLDivElement>(null);
  // Folders come, go and change name while this page is closed, and a plugin removed while it was off opens nothing anew.
  useEffect(() => {
    void seeFolderWays().catch(() => undefined);
  }, [turn]);
  // The band is the last of its page: with no room made under the button, the menu would open over the folders above it.
  useLayoutEffect(() => {
    if (!picking) return setAt(null);
    room.current?.scrollIntoView?.({ block: "nearest", behavior: "instant" });
    // A menu closes on any scroll, and this one is told of before the next frame.
    const frame = requestAnimationFrame(() => {
      if (!button.current) return;
      const { left, right, top, bottom } = button.current.getBoundingClientRect();
      setAt({ x: left, y: bottom + MENU_GAP, top, right });
    });
    return () => cancelAnimationFrame(frame);
  }, [picking]);
  if (offered.length === 0 && chosen.length === 0) return null;
  const pick = (folder: string, how: Pick) =>
    void pickFolder(folder, how).catch((e: unknown) =>
      fail({ card: "pluginFolders", text: saidPlainly(e) }),
    );
  const folders = free.map(
    (folder): Choice => ({
      key: folder.id,
      icon: "▸",
      label: folder.name,
      into: {
        label: t("pluginFolderWith"),
        choices: offered.map((one) => ({
          key: one.id,
          glyph: "puzzle",
          label: one.name,
          onPick: () => pick(folder.id, { plugin: one.id }),
        })),
      },
    }),
  );
  const seeks = folders.length >= FIND_FROM;
  const tall = Math.min(
    MENU_TALLEST,
    folders.length * ROW_TALL + (seeks ? FIND_TALL : 0) + MENU_EDGES,
  );
  return (
    <SettingsBand row="pluginFolders" which="pluginFolders">
      <p className="mb-2 ml-1 text-[12.5px] leading-snug text-faint">{t("pluginFoldersWhy")}</p>
      <ul className="border-t border-hair empty:hidden">
        {chosen.map((way) => (
          <Line key={way.folder} way={way} offered={offered} onPick={pick} />
        ))}
      </ul>
      {offered.length > 0 && folders.length > 0 && (
        <button
          ref={button}
          type="button"
          aria-haspopup="menu"
          aria-expanded={picking}
          className={`mt-3 ${mild}`}
          onClick={() => setPicking(true)}
        >
          {t("pluginFolderChoose")}
        </button>
      )}
      {picking && <div ref={room} aria-hidden="true" style={{ height: tall }} />}
      {at && (
        <Menu
          at={at}
          label={t("pluginFolderChoose")}
          choices={folders}
          find={seeks ? t("pluginFolderFind") : undefined}
          tallest={tall}
          onClose={() => setPicking(false)}
        />
      )}
    </SettingsBand>
  );
}
