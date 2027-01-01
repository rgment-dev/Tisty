import { useEffect, useRef, useState } from "react";
import type { Place } from "../agentDocs";
import { AGENTS_CHANGED, agentsTurn } from "../agentsSync";
import { useDeskActs } from "../desk";
import { fill } from "../locales";
import { useCardHere } from "../plugins/calls/interface/cards";
import { useHosted } from "../plugins/kept/opened";
import PluginCard from "../plugins/PluginCard";
import { saidPlainly } from "../refusal";
import type { Choice } from "./Menu";
import type { Anchor } from "./menuKeys";
import PlaceMenu from "./PlaceMenu";
import type { CardShown } from "./useProposal";

const turnable = (place: Place, folderOff: boolean) =>
  !folderOff && place.said.state !== "noConsent";

/** The card of the plugin that shows the folder of a document, over its words. */
export default function LentCard({
  card,
  writing,
  asleep,
  onDrawn,
  onGone,
  onFailed,
}: CardShown & {
  readonly writing: boolean;
  readonly asleep?: boolean;
  readonly onGone?: () => void;
  /** Told the name of the plugin whose card failed. */
  readonly onFailed?: ((name: string) => void) | undefined;
}) {
  const { doc, file, locked, editing, onEdit, onSettle, onTaken, onError } = card;
  const { papersChanged } = useDeskActs();
  const lent = useCardHere(file, JSON.stringify([locked, doc.here]));
  const [menu, setMenu] = useState<{ place: Place; point: Anchor } | null>(null);
  const leaves = useRef(onGone);
  leaves.current = onGone;
  useEffect(() => () => leaves.current?.(), []);
  const nobodys = lent.known && lent.mounted === null;
  useEffect(() => {
    if (nobodys) onDrawn?.();
  }, [nobodys, onDrawn]);
  const owner = useHosted().plugins.find((one) => one.id === lent.mounted?.plugin);
  if (!lent.mounted) return null;
  const name = owner?.name ?? lent.mounted.plugin;
  const failed = (problem: unknown) => onError(saidPlainly(problem));
  const before = () =>
    onSettle().catch((problem) => {
      failed(problem);
      throw problem;
    });
  const changed = () => window.dispatchEvent(new Event(AGENTS_CHANGED));
  const written = () => {
    if (editing) onEdit(false);
    void onTaken().then(papersChanged).catch(failed).finally(changed);
  };
  const nobodyWrites = locked || doc.kind === "memory" || doc.here === "otherComputer";
  const turning = (place: Place): Choice => {
    const paused = place.said.state === "off";
    return {
      key: "turn",
      label: fill(paused ? "agentResume" : "agentPause", place.named),
      glyph: paused ? "refresh" : "pause",
      onPick: () => void agentsTurn(place.assistant, paused).catch(failed).finally(changed),
    };
  };
  return (
    <>
      <PluginCard
        file={file}
        mounted={lent.mounted}
        locked={locked}
        editing={writing}
        rowsAbove={false}
        asleep={asleep}
        stands={JSON.stringify(doc)}
        onBefore={before}
        onWritten={written}
        places={doc.places.map((one) => one.at)}
        onMenu={(at, point) => {
          const place = doc.places.find((one) => one.at === at);
          if (place && turnable(place, doc.folderOff)) setMenu({ place, point });
        }}
        onEdit={nobodyWrites ? undefined : onEdit}
        onFailed={() => {
          lent.failed();
          onFailed?.(name);
        }}
        onTrouble={failed}
        onDrawn={onDrawn}
      />
      {menu && (
        <PlaceMenu
          at={menu.point}
          path={menu.place.folder || menu.place.at}
          choices={[turning(menu.place)]}
          onClose={() => setMenu(null)}
        />
      )}
    </>
  );
}
