import { useRef, useState } from "react";
import type { Ahead, Away, PausedUpdate, Row } from "../api/pluginKeeping";
import { fill, locale, t } from "../locales";
import { OFFICIAL_ICONS } from "../officialIcons";
import { OFFICIAL_WHY } from "../officialWords";
import { isOn, lackedBy, madeBy, mayTurn, shutFor, turnOnWord } from "../plugins/kept/keeping";
import { filedUnder, installedFor, NOTHING_SOUGHT } from "../plugins/running/sifting";
import Glyph from "./Glyph";
import Menu from "./Menu";
import type { Anchor } from "./menuKeys";
import PluginElsewhere from "./PluginElsewhere";
import PluginMark from "./PluginMark";
import PluginSift from "./PluginSift";
import { Told } from "./PluginStanding";
import { Knob, mild, off } from "./Rows";
import { searchField } from "./searchField";

const MENU_WIDE = 210;

const ownIcon = (id: string): string | undefined =>
  (OFFICIAL_ICONS as Readonly<Record<string, string>>)[id];

const ownWhy = (id: string): string | undefined => {
  const word = (OFFICIAL_WHY as Readonly<Record<string, Parameters<typeof t>[0]>>)[id];
  return word && t(word);
};

export interface Acts {
  readonly onTurn: (row: Row, on: boolean) => void;
  readonly onConfigure: (row: Row, permission?: string) => void;
  readonly onRemove: (row: Row) => void;
  readonly onUpdate: (row: Row) => void;
}

interface Shared extends Acts {
  readonly paused: readonly PausedUpdate[];
  /** The ones with a newer version in the directory. */
  readonly ahead: readonly Ahead[];
  /** The one whose newer version is being downloaded. */
  readonly bringing: string | null;
  readonly working: boolean;
}

interface CardProps extends Omit<Shared, "paused"> {
  readonly row: Row;
  readonly paused: PausedUpdate | null;
}

const pausedOf = (row: Row, paused: readonly PausedUpdate[]): PausedUpdate | null =>
  paused.find((one) => one.id === row.id) ?? null;

function Grid({ children }: { readonly children: React.ReactNode }) {
  return (
    <div className="@container">
      <ul className="grid gap-2.5 @min-[520px]:grid-cols-2">{children}</ul>
    </div>
  );
}

const shape = "flex min-w-0 flex-col rounded-[10px] px-3.5 py-3";
const card = `${shape} bg-sheet shadow-[var(--look-shade)]`;

interface HeadProps {
  readonly icon: string;
  readonly dim?: boolean;
  readonly name: string;
  readonly mark?: React.ReactNode;
  readonly children?: React.ReactNode;
}

function Head({ icon, dim, name, mark, children }: HeadProps) {
  return (
    <div className="flex min-h-7 items-center gap-2.5">
      <Glyph name={icon} className={`size-4 ${dim ? "text-faint" : "text-soft"}`} />
      <span className="flex min-w-0 flex-1 flex-wrap items-baseline gap-x-2 text-[13px] font-semibold">
        <span className={`min-w-0 [overflow-wrap:anywhere] ${dim ? "text-soft" : ""}`}>{name}</span>
        {mark}
      </span>
      {children}
    </div>
  );
}

const about = "mt-1 text-[12.5px] leading-snug empty:hidden [overflow-wrap:anywhere]";
const foot = "mt-auto flex flex-wrap gap-2 pt-2.5 empty:hidden";

function Newer({ newer }: { readonly newer: Ahead }) {
  return (
    <span role="status" className="mt-1.5 block text-[11.5px] leading-relaxed text-soft">
      <span className="font-semibold text-accent">{fill("pluginAhead", newer.version)}</span>
      {newer.asks !== null && ` · ${t(newer.asks ? "pluginAheadMore" : "pluginAheadSame")}`}
    </span>
  );
}

type UpdateProps = Pick<CardProps, "row" | "paused" | "bringing" | "working" | "onUpdate"> & {
  readonly newer?: Ahead;
};

function Update({ row, paused, newer, bringing, working, onUpdate }: UpdateProps) {
  if (!paused && !newer) return null;
  const busy = bringing === row.id;
  const asks = paused !== null || newer?.asks;
  return (
    <button
      type="button"
      aria-label={
        busy ? undefined : fill(asks ? "pluginUpdateLookNamed" : "pluginUpdateNamed", row.name)
      }
      aria-busy={busy}
      onClick={() => onUpdate(row)}
      disabled={working}
      className={mild}
    >
      {t(busy ? "helpPicturesBringing" : asks ? "pluginPausedLook" : "pluginUpdate")}
    </button>
  );
}

const whose = (row: Row): string =>
  row.provenance === "loose"
    ? t("pluginFromHere")
    : row.says
      ? `${madeBy({ ...row, ...row.says }).replace(/\.$/, "")}.`
      : "";

function CommunityCard(props: CardProps & { readonly community: boolean }) {
  const { row, paused, ahead, working, community, onTurn, onConfigure, onRemove } = props;
  const newer = !community || paused ? undefined : ahead.find((one) => one.id === row.id);
  const on = community ? isOn(row, paused) : row.turnedOff !== true;
  const why = community
    ? shutFor(row, paused).filter((one) => one.state !== "pluginTurnedOff")
    : [];
  return (
    <li data-item="" data-plugin={row.id} className={card}>
      <Head
        icon={row.says?.icon || "puzzle"}
        dim={!on || !community}
        name={row.name}
        mark={row.why !== "unbacked" && <PluginMark official={false} from={row.provenance} />}
      >
        <More row={row} working={working} onConfigure={onConfigure} onRemove={onRemove} />
        <Knob
          on={on}
          label={row.name}
          disabled={working || !community || !mayTurn(row, paused)}
          onPress={() => onTurn(row, !on)}
        />
      </Head>
      <p className={`${about} text-soft`}>{row.says?.description}</p>
      <p className="mt-1 text-[11.5px] leading-snug text-faint empty:hidden">{whose(row)}</p>
      {why.map((one) => (
        <Told key={`${one.state} ${one.why}`} {...one} />
      ))}
      {community && !newer && <PluginElsewhere row={row} paused={paused} />}
      {newer && <Newer newer={newer} />}
      <div className={foot}>{community && <Update {...props} newer={newer} />}</div>
    </li>
  );
}

function OfficialCard(props: CardProps) {
  const { row, paused, ahead, working, onTurn, onConfigure, onRemove } = props;
  const newer = paused ? undefined : ahead.find((one) => one.id === row.id);
  const on = isOn(row, paused);
  const [lacked] = paused ? [] : lackedBy(row);
  return (
    <li data-item="" data-plugin={row.id} data-official="" className={card}>
      <Head
        icon={row.says?.icon || ownIcon(row.id) || "puzzle"}
        dim={!on}
        name={row.name}
        mark={row.official && <PluginMark official bare from={row.provenance} />}
      >
        <More row={row} working={working} onConfigure={onConfigure} onRemove={onRemove} />
      </Head>
      <p className={`${about} text-soft`}>{row.says?.description || ownWhy(row.id)}</p>
      {row.standing === "safe" && !row.failed && (
        <span role="status" className="mt-1 block text-[11.5px] leading-relaxed text-hue-amber">
          {t("pluginStandingSafe")}
        </span>
      )}
      {shutFor(row, paused).map((one) => (
        <Told key={`${one.state} ${one.why}`} {...one} />
      ))}
      {!newer && <PluginElsewhere row={row} paused={paused} />}
      {newer && <Newer newer={newer} />}
      <div className={foot}>
        {!on && mayTurn(row, paused) && (
          <button
            type="button"
            aria-label={`${t(turnOnWord(row))} ${row.name}`}
            onClick={() => onTurn(row, true)}
            disabled={working}
            className={mild}
          >
            {t(turnOnWord(row))}
          </button>
        )}
        {lacked && (
          <button
            type="button"
            aria-label={`${t("pluginLacksAsk")} ${row.name}`}
            onClick={() => onConfigure(row, lacked.id)}
            disabled={working}
            className={mild}
          >
            {t("pluginLacksAsk")}
          </button>
        )}
        <Update {...props} newer={newer} />
      </div>
    </li>
  );
}

interface AwayProps {
  readonly one: Away;
  readonly working: boolean;
  readonly onInstall: (one: Away) => void;
}

function AwayCard({ one, working, onInstall }: AwayProps) {
  return (
    <li data-item="" data-away={one.id} className={`${shape} border border-dashed border-line`}>
      <Head icon={ownIcon(one.id) ?? "puzzle"} dim name={one.name} />
      <p className={`${about} text-faint`}>{ownWhy(one.id)}</p>
      <div className={foot}>
        <button
          type="button"
          aria-label={fill("pluginInstallTitle", one.name)}
          onClick={() => onInstall(one)}
          disabled={working}
          className={mild}
        >
          {t("pluginInstallGo")}
        </button>
      </div>
    </li>
  );
}

interface OfficialsProps extends Shared {
  readonly rows: readonly Row[];
  readonly away: readonly Away[];
  readonly onInstall: (one: Away) => void;
}

/** Tisty's own, installed or not, each always in the same place. */
export function OfficialCards({ rows, away, paused, onInstall, ...rest }: OfficialsProps) {
  const all = [...rows, ...away.filter((one) => !rows.some((row) => row.id === one.id))].sort(
    (one, other) => one.name.localeCompare(other.name, locale()),
  );
  if (all.length === 0) return null;
  return (
    <Grid>
      {all.map((one) =>
        "standing" in one ? (
          <OfficialCard key={one.id} row={one} paused={pausedOf(one, paused)} {...rest} />
        ) : (
          <AwayCard key={one.id} one={one} working={rest.working} onInstall={onInstall} />
        ),
      )}
    </Grid>
  );
}

type MoreProps = Pick<CardProps, "row" | "working" | "onConfigure" | "onRemove">;

function More({ row, working, onConfigure, onRemove }: MoreProps) {
  const button = useRef<HTMLButtonElement>(null);
  const [at, setAt] = useState<Anchor | null>(null);
  const said = fill("pluginMore", row.name);
  const open = () => {
    const box = button.current?.getBoundingClientRect();
    if (box)
      setAt((was) =>
        was
          ? null
          : { x: box.right - MENU_WIDE, y: box.bottom + 4, top: box.top, right: box.right },
      );
  };
  return (
    <>
      <button
        ref={button}
        type="button"
        aria-label={said}
        aria-haspopup="menu"
        aria-expanded={at !== null}
        disabled={working}
        onClick={open}
        className={`grid size-7 shrink-0 place-items-center rounded-md hover:bg-hover hover:text-ink ${
          at ? "bg-hover text-ink" : "text-faint"
        }`}
      >
        <Glyph name="more" />
      </button>
      {at && (
        <Menu
          at={at}
          label={said}
          wide={MENU_WIDE}
          choices={[
            {
              key: "configure",
              label: t("pluginConfigure"),
              glyph: "settings",
              onPick: () => onConfigure(row),
            },
            {
              key: "remove",
              label: t("pluginRemove"),
              icon: "✕",
              danger: true,
              apart: true,
              onPick: () => onRemove(row),
            },
          ]}
          onClose={() => setAt(null)}
        />
      )}
    </>
  );
}

interface CommunityProps extends Shared {
  readonly rows: readonly Row[];
  /** While they are not let in, each still shows how it will stand. */
  readonly community: boolean;
}

// Past this many they can be searched, and the ones turned off go under one line, so what is on stays in sight.
const FOLD_PAST = 8;

export function CommunityCards({ rows, ...rest }: CommunityProps) {
  const [sought, setSought] = useState(NOTHING_SOUGHT);
  if (rows.length === 0) return null;
  if (rows.length <= FOLD_PAST) return <Community rows={rows} {...rest} />;
  const all = sought.asked.trim() === "" && sought.category === null;
  const found = installedFor(rows, sought);
  return (
    <>
      <div data-sift="" className="mb-3 flex items-center gap-2">
        <input
          {...searchField}
          type="search"
          value={sought.asked}
          onChange={(event) => setSought({ ...sought, asked: event.target.value })}
          placeholder={t("pluginsFind")}
          aria-label={t("pluginsFind")}
          className={`min-w-0 flex-1 rounded-[10px] border border-line bg-bg px-3 py-1.5 text-[13px] ${off}`}
        />
        <PluginSift
          sought={sought}
          onSought={setSought}
          filed={filedUnder(rows.map((row) => ({ ...row, categories: row.says?.categories })))}
        />
      </div>
      {all ? <Folded rows={rows} {...rest} /> : <Community rows={found} {...rest} />}
      {found.length === 0 && (
        <p role="status" className="ml-1 text-[12.5px] text-faint">
          {t("explorerNone")}
        </p>
      )}
    </>
  );
}

function Community({ rows, paused, ...rest }: CommunityProps) {
  return (
    <Grid>
      {rows.map((row) => (
        <CommunityCard key={row.id} row={row} paused={pausedOf(row, paused)} {...rest} />
      ))}
    </Grid>
  );
}

function Folded({ rows, paused, ...rest }: CommunityProps) {
  const [open, setOpen] = useState(false);
  const quiet = (row: Row) =>
    row.turnedOff === true &&
    shutFor(row, pausedOf(row, paused)).every((one) => one.state === "pluginTurnedOff");
  const resting = rows.filter(quiet);
  if (resting.length < 2) return <Community rows={rows} paused={paused} {...rest} />;
  return (
    <>
      <Community rows={rows.filter((row) => !resting.includes(row))} paused={paused} {...rest} />
      <div data-folded="" className="my-2.5 flex items-center gap-3 px-1 py-1">
        <button
          type="button"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
          className="flex min-w-0 flex-1 items-center gap-2.5 rounded-md text-left text-[13px] font-medium"
        >
          <Glyph
            name="chevron"
            className={`size-4 text-faint transition-transform motion-reduce:transition-none ${open ? "" : "-rotate-90"}`}
          />
          {fill("pluginsOff", String(resting.length))}
        </button>
        {!open && <span className="text-[12.5px] text-faint">{t("pluginsOffWhy")}</span>}
      </div>
      {open && <Community rows={resting} paused={paused} {...rest} />}
    </>
  );
}
