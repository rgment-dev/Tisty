import { fill } from "../locales";
import Menu from "./Menu";
import type { Anchor } from "./menuKeys";
import PathSaid from "./PathSaid";

// Room for a folder in two or three lines, however long it is.
const WIDE = 260;

interface Props {
  readonly at: Anchor;
  /** Where it is, whole. */
  readonly path: string;
  /** What the person knows it by. */
  readonly named: string;
  readonly paused: boolean;
  readonly onTurn: () => void;
  readonly onClose: () => void;
}

/** What a card asks with `card.openMenu`: one place, to pause or go on with. */
export default function PlaceMenu({ at, path, named, paused, onTurn, onClose }: Props) {
  return (
    <Menu
      at={at}
      label={path}
      foot={
        <span className="text-[11.5px]">
          <PathSaid at={path} />
        </span>
      }
      wide={WIDE}
      choices={[
        {
          key: "turn",
          label: fill(paused ? "agentResume" : "agentPause", named),
          glyph: paused ? "refresh" : "pause",
          onPick: onTurn,
        },
      ]}
      onClose={onClose}
    />
  );
}
