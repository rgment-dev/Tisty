import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useId, useRef, useState } from "react";
import {
  chooseSync,
  type Keeper,
  keeperOf,
  keepers,
  makeRoom,
  type Offering,
  type Strays,
  straysAt,
} from "../core";
import { warningOf } from "../keepers";
import { fill, t } from "../locales";
import { saidPlainly } from "../refusal";

interface Props {
  busy: boolean;
  onTrouble: (said: string) => void;
  onDeciding?: (deciding: boolean) => void;
  onDone: (at: string) => void;
  pickOnly?: boolean;
}

interface Standing {
  at: string;
  keeper: Keeper;
  named?: string;
}

const HUE: Record<string, string> = {
  drive: "bg-[#1a73e8]",
  onedrive: "bg-[#0f6cbd]",
  icloud: "bg-[#5b8def]",
  dropbox: "bg-[#0061ff]",
  proton: "bg-[#6d4aff]",
};

const row =
  "flex w-full items-center gap-2.5 rounded-[10px] border px-3 py-2 text-left hover:bg-hover disabled:opacity-50 disabled:hover:bg-transparent";

export default function Keepers({ busy, onTrouble, onDeciding, onDone, pickOnly }: Props) {
  const [offers, setOffers] = useState<Offering[] | null>(null);
  const [standing, setStanding] = useState<Standing>();
  const [held, setHeld] = useState(false);
  const [strays, setStrays] = useState<Strays>();
  const [peeked, setPeeked] = useState(false);
  const [more, setMore] = useState(false);
  const rest = useId();

  useEffect(() => {
    setStrays(undefined);
    setPeeked(false);
    if (!standing) return;
    let mounted = true;
    straysAt(standing.at)
      .then((found) => mounted && setStrays(found))
      .catch(() => undefined)
      .finally(() => mounted && setPeeked(true));
    return () => {
      mounted = false;
    };
  }, [standing]);

  const troubled = useRef(onTrouble);
  troubled.current = onTrouble;
  useEffect(() => {
    keepers()
      .then((found) => setOffers(found ?? []))
      .catch((e) => {
        setOffers([]);
        troubled.current(saidPlainly(e));
      });
  }, []);

  useEffect(() => {
    onDeciding?.(Boolean(standing));
  }, [standing, onDeciding]);

  const stuck = busy || held;
  const here = offers?.filter((one) => one.at) ?? [];
  const gone = offers?.filter((one) => !one.at) ?? [];

  const browse = () => {
    if (stuck) return;
    setHeld(true);
    open({ directory: true })
      .then(async (at) => {
        if (typeof at !== "string") return;
        const told = await keeperOf(at);
        setStanding({ at: told.into, keeper: told.keeper, named: told.named });
      })
      .catch((e) => onTrouble(saidPlainly(e)))
      .finally(() => setHeld(false));
  };

  const take = (one: Offering) => {
    if (stuck || !one.at || !one.into) return;
    setStanding({ at: one.into, keeper: "cloud", named: one.named });
  };

  const settle = (work: Promise<unknown>, at: string) => {
    setHeld(true);
    work
      .then(() => onDone(at))
      .catch((e) => {
        onTrouble(saidPlainly(e));
        setHeld(false);
      });
  };

  const keep = () => {
    if (stuck || !standing) return;
    const room = makeRoom(standing.at);
    settle(pickOnly ? room : room.then(() => chooseSync(standing.at)), standing.at);
  };

  if (standing) {
    const warning = warningOf(standing.keeper, standing.named);
    return (
      <div className="flex flex-col gap-3">
        <div className="flex items-center gap-2.5 rounded-[10px] border border-accent bg-accent-soft px-3 py-2">
          <span className="min-w-0 flex-1">
            <span className="block text-[13px] font-medium">
              {standing.named ?? t("keepersOther")}
            </span>
            <span className="block truncate text-[11.5px] text-faint">{standing.at}</span>
          </span>
        </div>

        <div
          className={`rounded-[10px] border px-3 py-2 text-[11.5px] leading-relaxed ${
            warning.mild ? "border-hair bg-accent-soft text-soft" : "border-hue-amber/40 text-soft"
          }`}
        >
          <span className="block text-[12.5px] font-semibold text-ink">{warning.said}</span>
          {warning.why}
        </div>

        {strays?.unreadable && (
          <div
            role="alert"
            className="rounded-[10px] border border-hue-amber/40 px-3 py-2 text-[11.5px] leading-relaxed text-soft"
          >
            <span className="block text-[12.5px] font-semibold text-ink">
              {t("keepersUnreadable")}
            </span>
            {t("keepersUnreadableWhy")}
          </div>
        )}

        {(strays?.adrift ?? 0) > 0 && (
          <div
            role="status"
            className="rounded-[10px] border border-hair bg-accent-soft px-3 py-2 text-[11.5px] leading-relaxed text-soft"
          >
            <span className="block text-[12.5px] font-semibold text-ink">
              {fill("keepersStrays", `${strays?.adrift}`)}
            </span>
            {t("keepersStraysWhy")}
          </div>
        )}

        {(held || !peeked) && (
          <p aria-live="polite" className="text-[11.5px] text-faint motion-safe:animate-pulse">
            {t(held ? "movingStarting" : "checkingNow")}
          </p>
        )}
        <div className="flex items-center gap-4 text-[11.5px]">
          <button
            type="button"
            disabled={stuck}
            onClick={() => setStanding(undefined)}
            className="text-faint hover:text-ink disabled:opacity-60"
          >
            {t("welcomeBack")}
          </button>
          <button
            type="button"
            disabled={stuck}
            onClick={keep}
            className="ml-auto rounded-[10px] bg-accent px-4 py-2 text-[13px] font-medium text-white hover:opacity-90 disabled:opacity-60"
          >
            {t("keepersSave")}
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-2">
      {offers === null && (
        <p role="status" className="text-[11.5px] text-faint motion-safe:animate-pulse">
          {t("lookingNow")}
        </p>
      )}
      {here.map((one) => (
        <button
          key={one.key}
          type="button"
          disabled={stuck}
          onClick={() => take(one)}
          className={`${row} border-line`}
        >
          <Badge one={one} />
          <span className="min-w-0 flex-1">
            <span className="block text-[13px] font-medium">{one.named}</span>
            <span className="block truncate text-[11.5px] text-faint">{one.at}</span>
          </span>
          <span className="flex-none rounded-md bg-hue-green/10 px-1.5 py-0.5 text-[10.5px] tracking-wide text-hue-green">
            {t("keepersHere")}
          </span>
        </button>
      ))}

      <button type="button" disabled={stuck} onClick={browse} className={`${row} border-line`}>
        <span className="grid size-6 flex-none place-items-center rounded-md border border-dashed border-line text-[11.5px] text-faint">
          +
        </span>
        <span className="min-w-0 flex-1">
          <span className="block text-[13px] font-medium">{t("keepersOther")}</span>
          <span className="block truncate text-[11.5px] text-faint">{t("keepersOtherWhy")}</span>
        </span>
      </button>

      {gone.length > 0 && (
        <button
          type="button"
          aria-expanded={more}
          aria-controls={more ? rest : undefined}
          onClick={() => setMore(!more)}
          className="flex items-center gap-2 self-start rounded-md text-[11.5px] text-faint hover:text-ink"
        >
          {t("keepersMore")}
          <span aria-hidden="true" className="text-[9px]">
            {more ? "▾" : "▸"}
          </span>
        </button>
      )}
      {more && gone.length > 0 && (
        <div id={rest} className="flex flex-col gap-2.5">
          <p className="text-[11.5px] leading-relaxed text-faint">{t("keepersMissing")}</p>
          <ul className="grid grid-cols-2 gap-x-4 gap-y-2">
            {gone.map((one) => (
              <li key={one.key} className="flex min-w-0 items-center gap-2.5">
                <Badge one={one} />
                <span className="truncate text-[12.5px] text-soft">{one.named}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}

function Badge({ one }: { one: Offering }) {
  return (
    <span
      aria-hidden="true"
      className={`grid size-6 flex-none place-items-center rounded-md text-[11.5px] font-semibold ${
        HUE[one.key] ? `${HUE[one.key]} text-white` : "bg-soft text-panel"
      }`}
    >
      {one.named.slice(0, 1)}
    </span>
  );
}
