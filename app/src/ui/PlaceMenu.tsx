import type { Place } from "../agentDocs";
import { fill } from "../locales";
import Menu from "./Menu";
import type { Anchor } from "./menuKeys";
import PathSaid from "./PathSaid";

// Room for a folder in two or three lines, however long it is.
const WIDE = 260;

interface Props {
  readonly at: Anchor;
  readonly place: Place;
  readonly onTurn: () => void;
  readonly onClose: () => void;
}

/** What a card asks with `card.openMenu`: one place of its document, to pause or go on with. */
export default function PlaceMenu({ at, place, onTurn, onClose }: Props) {
  const named = place.folder || place.at;
  const paused = place.said.state === "off";
  return (
    <Menu
      at={at}
      label={named}
      foot={
        <span className="text-[11.5px]">
          <PathSaid at={named} />
        </span>
      }
      wide={WIDE}
      choices={[
        {
          key: "turn",
          label: fill(paused ? "agentResume" : "agentPause", place.named),
          glyph: paused ? "refresh" : "pause",
          onPick: onTurn,
        },
      ]}
      onClose={onClose}
    />
  );
}
