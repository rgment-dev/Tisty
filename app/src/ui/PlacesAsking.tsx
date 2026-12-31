import { useState } from "react";
import type { PlaceOffer } from "../api/pluginPlaces";
import { fill, t } from "../locales";
import type { PlacesAsked } from "../plugins/asking/asking";
import { troubleOf } from "../plugins/kept/keeping";
import { type Asking, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import PlaceSaid from "./PlaceSaid";
import { placeEndingsSaid, placeUseSaid } from "./placeWords";
import { mild, strong } from "./Rows";
import { plainToSee } from "./unseen";

function Offer({
  one,
  marked,
  busy,
  onTurn,
}: {
  one: PlaceOffer;
  marked: boolean;
  busy: boolean;
  onTurn: () => void;
}) {
  return (
    <li>
      <label className="flex items-start gap-2 py-1">
        <input
          type="checkbox"
          checked={marked}
          disabled={busy}
          onChange={onTurn}
          className="mt-0.5 shrink-0"
        />
        <span className="min-w-0 text-[11.5px] leading-relaxed text-ink">
          <PlaceSaid title={one.title} at={one.at} />
          {one.leads && (
            <span className="block text-soft">
              {t("pluginPlacesLeads")} <PathSaid at={one.leads} />
            </span>
          )}
        </span>
      </label>
    </li>
  );
}

/** Where the person says which folders or files of theirs a plugin may use, and for what. Only here is where each is told. */
export default function PlacesAsking({ asked, question }: Asking<PlacesAsked>) {
  const { ready, busy, trouble, no, yes } = useAnswer(question);
  const { shown } = asked;
  const [picked, setPicked] = useState<readonly PlaceOffer[]>([]);
  const [marked, setMarked] = useState<ReadonlySet<string>>(() => new Set());
  const [picking, setPicking] = useState(false);
  const [unfit, setUnfit] = useState<string>();
  const folder = shown.kind === "folder";
  const alone = shown.again !== null;
  const endings = placeEndingsSaid(shown.endings);
  const offers = [...picked, ...shown.offers];
  // Its name is up in the title: where it is goes there too, but for when it is told right below.
  const named = shown.offers.some((one) => one.at === shown.again?.at) ? null : shown.again;
  const here = offers.filter((one) => one.there);
  const later = offers.filter((one) => !one.there);
  const turn = (ticket: string) =>
    setMarked((was) => {
      const next = new Set(alone ? [] : was);
      if (was.has(ticket)) next.delete(ticket);
      else next.add(ticket);
      return next;
    });
  const look = async () => {
    setPicking(true);
    setUnfit(undefined);
    try {
      const found = await asked.pick();
      const tickets = found.map((one) => one.ticket);
      setPicked((was) => [...found, ...was]);
      if (tickets.length > 0) setMarked((was) => new Set([...(alone ? [] : was), ...tickets]));
    } catch (problem) {
      setUnfit(troubleOf(problem));
    } finally {
      setPicking(false);
    }
  };
  const rows = (some: readonly PlaceOffer[]) =>
    some.map((one) => (
      <Offer
        key={one.ticket}
        one={one}
        marked={marked.has(one.ticket)}
        busy={busy || picking}
        onTurn={() => turn(one.ticket)}
      />
    ));
  return (
    <Modal
      title={
        shown.again !== null
          ? fill("pluginPlacesAgain", asked.plugin, plainToSee(shown.again.title))
          : fill(folder ? "pluginPlacesFolders" : "pluginPlacesFiles", asked.plugin)
      }
      wide
      uncalled
      onClose={no}
    >
      {named && (
        <p className="mb-2 text-[11.5px] leading-relaxed text-soft">
          <PathSaid at={named.at} />
        </p>
      )}
      <ul className="text-[12.5px] leading-relaxed text-ink">
        {shown.uses.map((one) => (
          <li key={one}>
            {placeUseSaid(one, shown.kind)}
            {one === "in" && endings && ` ${endings}`}
          </li>
        ))}
      </ul>
      {offers.length > 0 && (
        <div className="mt-3 max-h-72 overflow-auto rounded-[10px] border border-hair px-3 py-1">
          <ul>{rows(here)}</ul>
          {later.length > 0 && (
            <>
              <p className="my-1 text-[11.5px] text-soft">{t("pluginPlacesLater")}</p>
              <ul>{rows(later)}</ul>
            </>
          )}
        </div>
      )}
      <button
        type="button"
        className={`${mild} mt-3`}
        disabled={busy || picking}
        onClick={() => void look()}
      >
        {t(folder ? "pluginPlacesLookFolder" : "pluginPlacesLookFiles")}
      </button>
      {shown.stopped.length > 0 && (
        <p className="mt-2 text-[11.5px] leading-relaxed text-soft">
          {fill("pluginPlacesStopped", shown.stopped.map(plainToSee).join(", "))}
        </p>
      )}
      <p className="mt-2 text-[11.5px] leading-relaxed text-faint">
        {t(shown.once ? "pluginPlacesOnce" : "pluginPlacesHere")}
      </p>
      {shown.held && (
        <p className="mt-2 text-[11.5px] leading-relaxed text-faint">{t("pluginPlacesHeld")}</p>
      )}
      <Trouble said={unfit ?? trouble} />
      <div className="mt-5 flex justify-end gap-2">
        <button type="button" className={mild} disabled={busy} onClick={no}>
          {t("pluginTargetsNo")}
        </button>
        <button
          type="button"
          className={strong}
          disabled={!ready || picking || marked.size === 0}
          onClick={() => yes([...marked])}
        >
          {fill("pluginTargetsYes", String(marked.size))}
        </button>
      </div>
    </Modal>
  );
}
